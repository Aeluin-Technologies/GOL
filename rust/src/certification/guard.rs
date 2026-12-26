//! One calculation, one full-partition read and one independent release check.

use sha2::{Digest, Sha256};

use super::{MAX_BYTES, Pin, encode, verify};
use crate::authorization::{Computation, Flow};
use crate::connection::{Connection, Stage};
use crate::deduction::{self, Engine, Error, Model, Scope, Snapshot};
use crate::knowledge::Unavailable;

/// Authorization evidence to match against the independent host authority.
/// The host binds the authenticated principal and rechecks every obligation
/// under one consistent decision revision at each stage.
#[derive(Clone, Copy)]
pub struct Request {
    scope: Scope,
    pin: Pin,
    previous: Option<[u8; 32]>,
    snapshot: [u8; 32],
    history: [u8; 32],
    stage: Stage,
}

impl Request {
    /// Tenant, typed program and logical revision.
    pub fn scope(&self) -> Scope {
        self.scope
    }

    /// Collection, archive and physical input bindings.
    pub fn pin(&self) -> Pin {
        self.pin
    }

    /// Exact database commitment, including disabled clauses.
    pub fn snapshot(&self) -> [u8; 32] {
        self.snapshot
    }

    /// Prior execution commitment on revision, or the independently
    /// authenticated custody-record digest on recovery. Resolve this
    /// entire ancestry at both decisions. Fresh evaluation has no parent.
    pub fn previous(&self) -> Option<[u8; 32]> {
        self.previous
    }

    /// Commitment to return after independent authorization of this stage.
    /// Echoing it without a policy decision is unsafe.
    #[must_use]
    pub fn commitment(&self) -> [u8; 32] {
        let mut digest = Sha256::new();
        digest.update(b"GOL/deduction/decision/v1\0");
        digest.update(self.history);
        digest.update([match self.stage {
            Stage::Read => 0,
            Stage::Release => 1,
        }]);
        digest.finalize().into()
    }
}

/// A verified closure released into a specific authorized calculation.
/// Keep this value inside that calculation. A cache hit or later use requires
/// reauthorization of the signed provenance and replay at the pinned scope.
pub struct Certified {
    pin: Pin,
    model: Model,
    bytes: Vec<u8>,
    history: [u8; 32],
    flow: Flow,
}

impl Certified {
    /// Canonical trace of logical derivations. Protect these bytes at
    /// least as strictly as the entire observed calculation.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// All facts, conclusions and applicable edges for this release.
    pub fn model(&self) -> &Model {
        &self.model
    }

    /// Opaque execution commitment for use with a signed custody record.
    /// Retain the actual dependencies and prior records for reauthorization.
    pub fn history(&self) -> [u8; 32] {
        self.history
    }

    /// Stored restrictions for this observation, including prior context.
    pub fn flow(&self) -> &Flow {
        &self.flow
    }
}

/// Trusted whole-partition policy for one evaluation or recovery.
///
/// The host authenticates the source, collection, archive, labels, control
/// dependencies and the complete derivation scope. A filtered partition
/// cannot stand for a fully authorized one. Only release the full closure
/// when all of it is authorized. Include prior signed custody evidence in
/// every recovery decision and retain it alongside the logical proof.
pub struct Guard<'a> {
    /// Independent authenticated commitments.
    pub pin: Pin,
    /// Complete immutable database, including inaccessible alternatives
    /// only when the host can authorize them all.
    pub snapshot: &'a Snapshot,
    /// Upper bound of facts, absence and every possible result.
    pub partition: &'a Flow,
    /// Rule, dictionary, source, solver and selection restrictions.
    pub program: &'a Flow,
    /// Branches, cache, proof storage and recovery dependencies.
    pub control: &'a Flow,
    /// Authorized output label for the whole closure.
    pub sink: &'a Flow,
    /// Exact purpose and destination.
    pub connection: &'a Connection,
}

#[derive(Clone, Copy)]
enum Operation<'a> {
    Evaluate,
    Recover(&'a [u8], [u8; 32]),
    Revise(&'a Certified),
}

impl Operation<'_> {
    fn previous(self) -> Option<[u8; 32]> {
        match self {
            Self::Revise(old) => Some(old.history),
            Self::Recover(_, custody) => Some(custody),
            Self::Evaluate => None,
        }
    }

    fn bind(self, digest: &mut Sha256) -> Result<(), Unavailable> {
        match self {
            Self::Evaluate => digest.update([0]),
            Self::Recover(bytes, custody) => {
                if bytes.len() > MAX_BYTES || custody == [0; 32] {
                    return Err(Unavailable);
                }
                // Disjoint from the obsolete proof-only recovery tag (1).
                digest.update([3]);
                digest.update(custody);
                digest.update(Sha256::digest(bytes));
            },
            Self::Revise(old) => {
                digest.update([2]);
                digest.update(old.history);
            },
        }
        Ok(())
    }
}

/// Poison on early return, unwinding or cancellation while a check is pending.
struct Attempt<'a> {
    context: &'a mut Computation,
    complete: bool,
}

impl Drop for Attempt<'_> {
    fn drop(&mut self) {
        if !self.complete {
            self.context.poison();
        }
    }
}

impl Guard<'_> {
    fn prepare(
        &self,
        ctx: &mut Computation,
        operation: Operation<'_>,
    ) -> Result<Request, Unavailable> {
        for label in [self.partition, self.program, self.control] {
            ctx.observe(label).map_err(|_| Unavailable)?;
        }
        if let Operation::Revise(old) = operation {
            ctx.observe(&old.flow).map_err(|_| Unavailable)?;
            if self.pin.collection() != old.pin.collection() ||
                self.pin.archive() != old.pin.archive()
            {
                return Err(Unavailable);
            }
        }
        ctx.check_write(
            self.sink,
            &self.connection.destination,
            &self.connection.purpose,
        )
        .map_err(|_| Unavailable)?;
        let current = ctx.current_label().map_err(|_| Unavailable)?;
        let bindings = serde_json::to_vec(&(
            current,
            self.partition,
            self.program,
            self.control,
            self.sink,
            &self.connection.destination,
            &self.connection.purpose,
        ))
        .map_err(|_| Unavailable)?;
        let snapshot = self.pin.commitment(self.snapshot);
        let mut digest = Sha256::new();
        digest.update(b"GOL/deduction/execution/v1\0");
        digest.update(snapshot);
        operation.bind(&mut digest)?;
        digest.update(bindings);
        Ok(Request {
            scope: self.snapshot.scope(),
            pin: self.pin,
            previous: operation.previous(),
            snapshot,
            history: digest.finalize().into(),
            stage: Stage::Read,
        })
    }

    fn derive(&self, engine: &dyn Engine) -> Result<Model, Error> {
        let trace = engine.derive(self.snapshot)?;
        deduction::verify(self.snapshot, &trace)
    }

    fn certify(
        &self,
        operation: Operation<'_>,
        proposed: Result<Model, Error>,
        request: &Request,
    ) -> Result<Certified, Unavailable> {
        let proposed = proposed.map_err(|_| Unavailable)?;
        let (bytes, model) = match operation {
            Operation::Recover(bytes, _) => (bytes.to_vec(), proposed),
            Operation::Evaluate | Operation::Revise(_) => {
                let bytes =
                    encode(self.pin, &proposed).map_err(|_| Unavailable)?;
                let checked = verify(self.pin, self.snapshot, &bytes)
                    .map_err(|_| Unavailable)?;
                (bytes, checked)
            },
        };
        Ok(Certified {
            pin: self.pin,
            bytes,
            model,
            history: request.history,
            flow: self.sink.clone(),
        })
    }

    fn run(
        &self,
        context: &mut Computation,
        operation: Operation<'_>,
        work: impl FnOnce() -> Result<Model, Error>,
        mut authorize: impl FnMut(Stage, &Request) -> Option<[u8; 32]>,
    ) -> Result<Certified, Unavailable> {
        let mut attempt = Attempt {
            context,
            complete: false,
        };
        let mut request = self.prepare(attempt.context, operation)?;
        if authorize(Stage::Read, &request) != Some(request.commitment()) {
            return Err(Unavailable);
        }
        let output = self.certify(operation, work(), &request)?;
        request.stage = Stage::Release;
        if authorize(Stage::Release, &request) != Some(request.commitment()) {
            return Err(Unavailable);
        }
        attempt.complete = true;
        Ok(output)
    }

    async fn run_async<F: Future<Output = Option<[u8; 32]>>>(
        &self,
        context: &mut Computation,
        operation: Operation<'_>,
        work: impl FnOnce() -> Result<Model, Error>,
        mut authorize: impl FnMut(Stage, Request) -> F,
    ) -> Result<Certified, Unavailable> {
        let mut attempt = Attempt {
            context,
            complete: false,
        };
        let mut request = self.prepare(attempt.context, operation)?;
        if authorize(Stage::Read, request).await != Some(request.commitment())
        {
            return Err(Unavailable);
        }
        let output = self.certify(operation, work(), &request)?;
        request.stage = Stage::Release;
        if authorize(Stage::Release, request).await !=
            Some(request.commitment())
        {
            return Err(Unavailable);
        }
        attempt.complete = true;
        Ok(output)
    }

    /// Check the entire partition before invoking an isolated engine. Replay
    /// its output independently and reauthorize before returning a result.
    ///
    /// # Errors
    ///
    /// Denial, stale decision, label mismatch or engine failure poisons
    /// the context and returns one opaque error.
    pub fn evaluate(
        &self,
        context: &mut Computation,
        engine: &dyn Engine,
        authorize: impl FnMut(Stage, &Request) -> Option<[u8; 32]>,
    ) -> Result<Certified, Unavailable> {
        self.run(
            context,
            Operation::Evaluate,
            || self.derive(engine),
            authorize,
        )
    }

    /// Replay evidence without invoking a generator. Supply the digest
    /// of an independently authenticated custody record covering the bytes,
    /// scope, effective label and complete dependency history. Include its
    /// label in [`Guard::control`] and reauthorize the record and all its
    /// dependencies via [`Request::previous`] at both decisions.
    ///
    /// # Errors
    ///
    /// A zero custody digest, invalid proof, stale decision or denial
    /// poisons the context.
    pub fn recover(
        &self,
        context: &mut Computation,
        bytes: &[u8],
        custody: [u8; 32],
        authorize: impl FnMut(Stage, &Request) -> Option<[u8; 32]>,
    ) -> Result<Certified, Unavailable> {
        self.run(
            context,
            Operation::Recover(bytes, custody),
            || verify(self.pin, self.snapshot, bytes),
            authorize,
        )
    }

    /// Apply one authenticated fact revision to the same program and
    /// collection. Retain the previous flow and reauthorize its history.
    ///
    /// # Errors
    ///
    /// A scope mismatch, stale revision, failed proof or refused decision
    /// poisons the context.
    pub fn revise(
        &self,
        context: &mut Computation,
        previous: &Certified,
        authorize: impl FnMut(Stage, &Request) -> Option<[u8; 32]>,
    ) -> Result<Certified, Unavailable> {
        self.run(
            context,
            Operation::Revise(previous),
            || previous.model.revise(self.snapshot),
            authorize,
        )
    }

    /// [`Self::evaluate`] with asynchronous read and release decisions.
    /// The bounded solver itself executes synchronously on the calling task.
    ///
    /// # Errors
    ///
    /// Same as [`Self::evaluate`]. Cancellation during authorization poisons
    /// the context and exposes no model.
    pub async fn evaluate_async<F: Future<Output = Option<[u8; 32]>>>(
        &self,
        context: &mut Computation,
        engine: &(dyn Engine + Sync),
        authorize: impl FnMut(Stage, Request) -> F,
    ) -> Result<Certified, Unavailable> {
        self.run_async(
            context,
            Operation::Evaluate,
            || self.derive(engine),
            authorize,
        )
        .await
    }

    /// [`Self::recover`] with asynchronous read and release decisions.
    ///
    /// # Errors
    ///
    /// Same as [`Self::recover`]. An interrupted authorization poisons the
    /// context.
    pub async fn recover_async<F: Future<Output = Option<[u8; 32]>>>(
        &self,
        context: &mut Computation,
        bytes: &[u8],
        custody: [u8; 32],
        authorize: impl FnMut(Stage, Request) -> F,
    ) -> Result<Certified, Unavailable> {
        self.run_async(
            context,
            Operation::Recover(bytes, custody),
            || verify(self.pin, self.snapshot, bytes),
            authorize,
        )
        .await
    }

    /// [`Self::revise`] with asynchronous read and release decisions.
    ///
    /// # Errors
    ///
    /// Same as [`Self::revise`]. An interrupted authorization poisons the
    /// context.
    pub async fn revise_async<F: Future<Output = Option<[u8; 32]>>>(
        &self,
        context: &mut Computation,
        previous: &Certified,
        authorize: impl FnMut(Stage, Request) -> F,
    ) -> Result<Certified, Unavailable> {
        self.run_async(
            context,
            Operation::Revise(previous),
            || previous.model.revise(self.snapshot),
            authorize,
        )
        .await
    }
}
