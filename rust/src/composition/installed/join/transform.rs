//! Pure product-to-record construction over immutable admitted occurrences.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    Computation, Error, Joined, MAX_PAYLOAD_BYTES, Name, Occurrence,
    QualifiedName, Requirements, Schema, Unavailable, analysis, encoding,
};
use crate::composition::source;

mod foreign;
pub use foreign::{ForeignInvocation, ForeignProposal, VerifiedForeign};

/// A complete field renaming and record construction. Every product column
/// and every target field must occur exactly once. No payload conversion,
/// effect, optional member, external implementation or implicit import.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecordTransform {
    /// Globally scoped installation revision of the product consumer.
    pub installation: QualifiedName,
    /// Qualified read-only action whose product is transformed.
    pub consumer: QualifiedName,
    /// Exact concrete result record in the installed schema.
    pub output: Name,
    /// Additional guard required for this transformation.
    pub obligation: QualifiedName,
    /// Pairs of output field and input port. Order is immaterial.
    pub fields: Vec<(Name, QualifiedName)>,
}

/// Verified records bound to their original producer manifests, product
/// occurrences, controls and operation. This value confers no authority.
pub struct RecordBatch<'a> {
    transform: &'a RecordTransform,
    joined: &'a Joined<'a>,
    requirements: Requirements,
    values: Vec<Vec<u8>>,
}

impl RecordBatch<'_> {
    /// Exact transformation and full provenance, including unmatched inputs.
    pub fn binding(&self) -> (&RecordTransform, &Joined<'_>) {
        (self.transform, self.joined)
    }

    /// Canonical record bytes with each ordered source occurrence vector.
    /// Equal records from different products remain distinct.
    pub fn records(
        &self,
    ) -> impl ExactSizeIterator<Item = (&[u8], &[&Occurrence])> {
        self.values
            .iter()
            .map(Vec::as_slice)
            .zip(self.joined.products.iter().map(Vec::as_slice))
    }

    /// Effective data, history, control, result and operation requirements.
    pub fn requirements(&self) -> &Requirements {
        &self.requirements
    }
}

impl RecordTransform {
    /// Constructs at most 1 MiB of canonical records in product order.
    /// The caller must authenticate the complete current installation,
    /// input manifests, contract, concrete route and requirements in both
    /// decisions. The first precedes payload access. The second follows
    /// independent field replay. Reauthorize separately at any later use.
    ///
    /// # Errors
    ///
    /// Every invalid mapping, quota, value, flow, evidence or authority
    /// failure poisons the computation and returns the same opaque error.
    pub fn apply<'a>(
        &'a self,
        joined: &'a Joined<'a>,
        schema: &Schema,
        context: &mut Computation,
        mut authorize: impl FnMut(&Self, &Joined<'_>, &Requirements) -> bool,
    ) -> Result<RecordBatch<'a>, Unavailable> {
        context.checked(|context| {
            let layout =
                self.layout(joined, schema).map_err(|_| Unavailable)?;
            let requirements = self.observe(joined, schema, context)?;
            if !authorize(self, joined, &requirements) {
                return Err(Unavailable);
            }
            let values =
                self.construct(joined, &layout).map_err(|_| Unavailable)?;
            self.replay(joined, schema, &values)
                .map_err(|_| Unavailable)?;
            if !authorize(self, joined, &requirements) {
                return Err(Unavailable);
            }
            Ok(RecordBatch {
                transform: self,
                joined,
                requirements,
                values,
            })
        })
    }

    fn layout<'a>(
        &'a self,
        joined: &Joined<'_>,
        schema: &Schema,
    ) -> Result<BTreeMap<&'a Name, usize>, Error> {
        if joined.contract.consumer != self.consumer ||
            joined.installed.installation(&self.consumer) !=
                Some(&self.installation) ||
            joined.installed.contract.schema != encoding::pin(Some(schema))?
        {
            return Err(Error::Binding);
        }
        let fields =
            schema.record_fields(&self.output).ok_or(Error::Contract)?;
        if self.fields.len() != joined.columns.len() ||
            fields.len() != self.fields.len()
        {
            return Err(Error::Contract);
        }
        let consumer = joined
            .installed
            .actions
            .get(&self.consumer)
            .ok_or(Error::Binding)?;
        let mut budget = source::MAX_BYTES;
        super::super::charge(&self.obligation, &mut budget)?;
        let mut seen = BTreeSet::new();
        let mut layout = BTreeMap::new();
        for (field, port) in &self.fields {
            let target = fields.get(field).ok_or(Error::Contract)?;
            let argument = consumer.reads.get(port).ok_or(Error::Binding)?;
            let (index, column) = joined
                .columns
                .iter()
                .enumerate()
                .find(|(_, input)| input.port == *port)
                .ok_or(Error::Binding)?;
            if !seen.insert(index) ||
                layout.insert(field, index).is_some() ||
                !schema.assignable(column.shape.as_str(), argument.as_str()) ||
                !schema.assignable(argument.as_str(), target.as_str())
            {
                return Err(Error::Contract);
            }
        }
        Ok(layout)
    }

    fn observe(
        &self,
        joined: &Joined<'_>,
        schema: &Schema,
        context: &mut Computation,
    ) -> Result<Requirements, Unavailable> {
        context
            .observe(&joined.requirements.flow)
            .map_err(|_| Unavailable)?;
        let mut requirements = Requirements {
            flow: context.current_label().map_err(|_| Unavailable)?.clone(),
            obligations: joined.requirements.obligations.clone(),
        };
        requirements.obligations.insert(self.obligation.clone());
        let target = schema
            .requirements(self.output.as_str())
            .map_err(|_| Unavailable)?;
        analysis::observe(
            &mut requirements.flow,
            &mut requirements.obligations,
            &target.flow,
            &target.obligations,
        )
        .map_err(|_| Unavailable)?;
        context
            .observe(&requirements.flow)
            .map_err(|_| Unavailable)?;
        let step = joined
            .installed
            .actions
            .get(&self.consumer)
            .ok_or(Unavailable)?;
        if !requirements
            .flow
            .permits_release(&step.destination, &step.purpose)
        {
            return Err(Unavailable);
        }
        Ok(requirements)
    }

    fn construct(
        &self,
        joined: &Joined<'_>,
        layout: &BTreeMap<&Name, usize>,
    ) -> Result<Vec<Vec<u8>>, Error> {
        let mut values = Vec::with_capacity(joined.products.len());
        let mut budget = MAX_PAYLOAD_BYTES;
        for tuple in &joined.products {
            // GOL names are ASCII identifiers and source values are already
            // canonical. Copy nested bytes verbatim to retain concrete tags.
            let mut record = Vec::new();
            let mut append = |bytes: &[u8]| -> Result<(), Error> {
                budget =
                    budget.checked_sub(bytes.len()).ok_or(Error::Limit)?;
                record.extend_from_slice(bytes);
                Ok(())
            };
            append(br#"{"fields":{"#)?;
            for (position, (field, &index)) in layout.iter().enumerate() {
                if position != 0 {
                    append(b",")?;
                }
                append(b"\"")?;
                append(field.as_str().as_bytes())?;
                append(b"\":")?;
                append(&tuple.get(index).ok_or(Error::Binding)?.value)?;
            }
            append(br#"},"type":""#)?;
            append(self.output.as_str().as_bytes())?;
            append(br#""}"#)?;
            values.push(record);
        }
        Ok(values)
    }

    // Decode using the authoritative schema, then independently look up
    // every source by its declared port, without the construction layout.
    pub(super) fn replay(
        &self,
        joined: &Joined<'_>,
        schema: &Schema,
        values: &[Vec<u8>],
    ) -> Result<(), Error> {
        if values.len() != joined.products.len() {
            return Err(Error::Encoding);
        }
        for (record, tuple) in values.iter().zip(&joined.products) {
            schema
                .validate(self.output.as_str(), record)
                .map_err(|_| Error::Contract)?;
            let value: serde_json::Value =
                serde_json::from_slice(record).map_err(|_| Error::Encoding)?;
            if value.get("type").and_then(serde_json::Value::as_str) !=
                Some(self.output.as_str())
            {
                return Err(Error::Contract);
            }
            let fields = value
                .get("fields")
                .and_then(serde_json::Value::as_object)
                .ok_or(Error::Encoding)?;
            for (field, port) in &self.fields {
                let member =
                    fields.get(field.as_str()).ok_or(Error::Encoding)?;
                let (_, row) = joined
                    .columns
                    .iter()
                    .zip(tuple)
                    .find(|(column, _)| column.port == *port)
                    .ok_or(Error::Binding)?;
                if serde_json::to_vec(member).map_err(|_| Error::Encoding)? !=
                    row.value
                {
                    return Err(Error::Encoding);
                }
            }
        }
        Ok(())
    }
}
