# Typed relational rules, profile 1

A GOL `rules` block names a finite collection of relations. Its body is
accepted by `galadril_ontology::rules::Program::compile`. The archive reader
can check this same fragment with the `archive` feature alone.

```gol
rules Paths {
    domain Node = A | B | C;
    input Edge(Node, Node);
    output Reach(Node, Node);

    rule seed: Reach(?x, ?y) :- Edge(?x, ?y);
    rule step: Reach(?x, ?z) :- Reach(?x, ?y), Edge(?y, ?z);
    rule directRefutation: !Reach(?x, ?y) :- !Edge(?x, ?y);
}
```

Here the author explicitly chooses a direct refutation as evidence against
reachability. Support from a path and an opposing direct assertion can
coexist. Neither entails an unrelated conclusion. The rule has a specific
interpretation in this example. Removing it makes opposing direct assertions
irrelevant to the output. The engine never infers refutation from a missing
edge, failed read or authorization denial.

## Syntax and types

```text
block     ::= declaration+
declaration ::= "domain" id "=" id ("|" id)* ";"
              | ("input" | "output") id "(" id ("," id)* ")" ";"
              | "rule" id ":" literal ":-" literal ("," literal)* ";"
literal   ::= "!"? id "(" term ("," term)* ")"
term      ::= "?" id | id
id        ::= [A-Za-z_][A-Za-z0-9_]{0,63}
```

Space, tab, CR, LF, line comments starting with `//` and unnested
`/* ... */` comments may separate tokens. Operators are indivisible.
Names are case sensitive. Domains, predicates and rules each have a
separate namespace within the block. Each namespace has unique keys.
The block contains at least one input predicate and one rule. Declarations
may refer forward. A relation has a nonempty ordered signature of existing
nominal domains. Each domain has a nonempty set of distinct constants.
A constant in a literal belongs to its argument's declared domain.
Two domains containing identical strings are still distinct.

A variable is local to its rule. Every occurrence has the same nominal
domain. All head variables occur in the body. Variables absent from the head
range over their full domains in the body. Rule heads refer only to outputs.
A body may refer to either kind of relation, including the head relation.
The body is a nonempty conjunction. Duplicate source literals are rejected.
Two distinct literals may instantiate to one premise, since conjunction
is idempotent. Named rules with identical ground clauses remain separate
witnesses. The only operators are positive conjunction, rule union and
recursion over a finite dictionary. Both evidence channels are positive.

## Evaluation and correction

```rust
use galadril_ontology::deduction::{Engine, Reference, Scope, verify};
use galadril_ontology::rules::{Polarity::Support, Program};

fn evaluate(body: &str, tenant: [u8; 32]) -> Result<(), Box<dyn std::error::Error>> {
    let program = Program::compile(body)?;
    let pin = program.digest()?;
    let ab = program.atom("Edge", &["A", "B"], Support)?;
    let bc = program.atom("Edge", &["B", "C"], Support)?;
    let ac = program.atom("Reach", &["A", "C"], Support)?;
    let first = program.snapshot(Scope::new(tenant, pin, 1)?, &[ab, bc])?;
    let model = verify(&first, &Reference.derive(&first)?)?;
    assert!(model.contains(ac));
    let next = program.snapshot(Scope::new(tenant, pin, 2)?, &[ab])?;
    assert!(!model.revise(&next)?.contains(ac));
    Ok(())
}
```

This example shows logical replacement following an authorized factual
correction. For revocation of a read permission, stop evaluation or
release, invalidate affected access decisions and reauthorize the complete
partition. Never simulate access loss by deleting a fact. Before handing
the partition to any engine, the host authenticates the enclosing module,
rule block, compiler profile, program digest, tenant, exact revision and
complete input set. Raw numeric keys must be resolved afresh against that
dictionary. The host includes the labels and obligations of every predicate,
including empty relations, and of branch controls in the observation
context. Recheck these before returning any result or diagnostic. An
unavailable relation invalidates this operation. A model or certificate
cannot authorize a read or a write.

A ground witness resolves through `program.origin(rule_id)` to its named
rule and exact binding map. Use `program.tuple(atom)` for the head and
premises, `model.supports()` for all applicable edges and
`model.certificate()` for a well-founded first-witness trace. The
[ground semantics and correction algorithm](deduction.md) apply after
grounding. The host authenticates the program and the observations
separately from logical replay.

## Grounding argument and bounds

For each predicate with domains D₁ through Dₙ, the dictionary contains
exactly its two evidence channels times D₁ × … × Dₙ. For each rule,
enumerate its variables in lexical order. The empty variable product
contains one assignment. For a nonempty product, division and remainder
by the last width select the prefix rank and last digit. Induction on
the width list gives a unique point per rank. Each literal substitutes
every occurrence of a variable with the corresponding coordinate. Lookup
therefore preserves equal occurrences, constants, predicate and polarity.

The checker uses a different argument. It checks every dictionary row for
nominal membership, compares the sorted inverse keys with the dense row
positions and recomputes cardinality. A finite subset of the full product
with equal cardinality is the full product. For each named rule the checker
reconstructs the variable domains from the body and checks the head.
Each recorded assignment must have exactly those keys, admissible values
and a strictly increasing position in binding order. The number of rows
must equal the independently computed product. The same cardinality
argument establishes exhaustive substitution. For each row the checker
compares the head directly with the decoded tuple and checks both
inclusions between the substituted body and the executed premise set.
It never calls the forward coordinate decoder or forward literal resolver.
The least model of the resulting program thus answers exactly the ground
instances of the admitted source rules.

This is a mathematical argument and an executable audit. The scalar
product bound and mixed-radix coordinate operations live in the shared
Verus kernel. The scanner, typed tree, collections, iteration, inverse
checker and byte codec remain in the trusted implementation. Both passes
rely on the same parsed source. The independent graph oracle enumerates
all 512 three-node digraphs, including loops, and checks transitive closure
against a matrix recurrence. This covers that finite family only.

| Resource | Inclusive maximum |
| --- | ---: |
| UTF-8 bytes in the body | 65,536 |
| Bytes in an identifier | 64 |
| Domain members | 256 |
| Arguments per relation | 8 |
| Variables per rule | 16 |
| Literals per body | 32 |
| Signed dictionary entries per block | 16,384 |
| Ground clauses per block | 4,096 |
| Distinct asserted facts per snapshot | 4,096 |
| Bytes per GOLD image | 524,288 |

The compiler computes all products and their cumulative budgets before
materializing tuples or substitutions. Products grow exponentially with
variable count, even for empty data. With U signed keys, G ground clauses,
arity A, V variables, W premises, and maximum domain size D, coordinate
selection costs O((UA + GV)D) with ordered-set iteration. Literal lookup
adds O(GWA(log U + log(V+1))) with bounded identifier lengths.
The independent bidirectional audit costs O(GW²A log(V+1)) plus typing,
membership and dictionary checks. No stack recursion depends on input
depth. Provision separate budgets for simultaneous blocks and tenants.

## GOLD binary payload, version 1

All integer fields are unsigned and big-endian. The encoding is canonical
within this profile. SHA-256 of the entire payload is the program digest.
Any change to this interpretation requires a new profile and a fresh
compilation from reviewed source. Old archives without rules confer no
implicit rules.

1. ASCII `GOLD`, a single version byte 1, a u32 source byte length and
   the canonical UTF-8 rules body. Domain declarations precede predicates
   and rules. Sort each group by name, each domain by member, and body
   literals by predicate, polarity (support first), then argument sequence
   (constants before variables, then lexical names). Keep one space after
   each declaration keyword and remove all other trivia.
2. A u16 count of signed dictionary keys. Dense zero-based atom numbers
   follow predicate, argument value sequence, then polarity in that order.
   The typed source uniquely determines the dictionary.
3. A u16 count of source rules. For each rule in name order emit a u16
   assignment count and a u8 variable count. For each assignment in
   lexical order emit one u8 zero-based domain ordinal per variable,
   in variable name order.
4. A u16 count of executable clauses. Dense zero-based clause identifiers
   follow the assignments above. Each row has a u16 head atom, a u8
   premise count and sorted distinct u16 premise atoms. No trailing data.

`Program::from_bytes` bounds the image and source, recompiles the source,
runs the audit and compares every byte. A different valid program can
pass self-consistency checks. Match the independently authenticated pin
or use `verify_bytes` on an independently compiled program. A frozen
one-member fixture exercises truncation and altered executable bytes.

## Implementation choices

The [research comparison](research.md) discusses Soufflé, RDFox and Open
Ontologies. A specialized indexed join engine can avoid materializing many
unused substitutions, provided it returns evidence checked against the
same interpretation. Equality rewriting would require justification for
each merge and splitting on revision. The explicit two-channel dictionary
avoids those extra commitments. Keep the profile and replay boundary
independent of the choice of engine.

[Motik, Nenov, Piro and Horrocks](https://www.cs.ox.ac.uk/people/ian.horrocks/Publications/download/2015/MNPH15b.pdf#page=1)
study backward/forward maintenance when alternative derivations make
overdeletion expensive. The reference engine conservatively invalidates
a dependency cone and rederives supported consequences, with full replay
afterward. A future backward search can reduce this work on highly
redundant data. It must still account for unfounded recursive components
and preserve every observed security obligation.

## Sparse analysis and in-memory replay

The optional `sparse_rules` keyword checks the same finite grammar and
nominal constraints. An analyzer may retain the checked template without
enumerating all possible groundings. A project containing even one such
block **cannot** publish a security contract, export or archive. There is
no sparse wire representation in this milestone. The eager profile and its
GOLD bytes remain the publication path.

`SparseProgram::audit` accepts only input tuples from a single already
admitted view. It checks every input again, then compares a synchronous
indexed fixed point with a separate final-relation replay. The API releases
no model. A host must protect invocation, failure, resource use and timing
as observations of the full admitted view. There is no cross-call state.
See the [mathematical contract](scalable-knowledge.md#5-signed-sparse-deduction).

The generator stores positional postings per signed relation. The checker
rebuilds sorted columns from the proposed rows, resolves every occurrence
in canonical order, and rejects duplicate substitutions. Membership and
equal cardinality prove exact support equality. Each derived row must
match the minimum pair of depth and origin over enabled substitutions.
Descending depth rules out cycles without a base. The Verus obligations
cover the scalar position predicate, existence and uniqueness of the pivot.
Rust indexes, allocation and replay are tested separately.

| Bound per audit | Limit |
| --- | ---: |
| Realized signed rows including inputs | 16,384 |
| Enabled rule assignments | 65,536 |
| Work charges across generation and replay | 4,000,000 |
| Logical byte reservations | 128 MiB |

A row reserves 2,048 + 640 times its arity for both phases. Each assignment
reserves 2,048 + 768 times the number of variables for the support and
first-witness copies. Reservations accumulate without refunds. Whichever
limit applies first stops evaluation. These deterministic charges do not
measure RSS. Bounded source sizes, arity and body length also constrain
temporary state. A work charge covers a bounded local operation such as
a pivot, a recursive visit or a candidate row, with separate checkpoints
for index construction. Cancellation is cooperative. Sorting one bounded
column can finish before the next checkpoint. No partial result is returned.
All tests with changed inputs at this stage use cold recomputation.
