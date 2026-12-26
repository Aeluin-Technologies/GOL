# GOL composition and scientific contracts

Draft 1 for review. This extends [P2 §§3, 7–9](../scalable-knowledge.md)
for GOLM v2. Retain the [v1 language and behavior](../composition.md).
In particular, its existing round trip exercises two plugins. The new
obligation is to verify the **installed union** including aliases and
indirect triggers. No v2 syntax, byte assignment or runtime is enabled here.

## Two inputs to linking

The compiler emits a static contract per named plan. The linker consumes
those contracts and an independently admitted binding. The records below
specify logical fields. Set-valued fields have unique qualified keys and
canonical order. Lists preserve declared positions. Reject duplicates before
collection, unbounded fields and unresolved references.

| Record | Required fields and checks |
| --- | --- |
| Interface | Exact module and version, owner declaration, published imports, exported types, slots, operations and constraints. A local symbol uses a declaration key under P2 §4. |
| Plugin | Qualified definition and version, implemented interfaces, provided and required capabilities, contributed actions and extension points. A capability specifies an operation contract and maximum effects. Installation alone grants no permission. |
| Extension point | Owner, accepted contracts, closed required and optional slots, cardinalities, correlation and completion rules, one mode and result port. A contribution names the slot, producer revision and distinct physical output. |
| Port | Direction, version, nominal type, immutable or writable use, concrete key projection, time, multiplicity, flow and guards. Read inputs check producer ≤ consumer. Writable bindings are invariant. |
| Operation | Typed product and result, precondition, outcomes including failure, postconditions, read/write/emit sets, triggers, dispatch targets, guards, purpose, destinations, implementation constraint, determinism and budget. |
| Installed binding | Exact approved installation vector, pinned archives, capability implementations, normalized resource and alias map, slot roster, issuer and authority revisions, and all host dispatch and effect routes in scope. |
| Checked plan | Binding and contract pins, selected slots, adapters, complete typed edges with reasons, effect upper bounds, protocol checks, propagated requirements and canonical schedule. |

Check the authorized complete installation before resolving candidates.
An optional slot may be absent only with an admitted completeness record.
Denial never supplies absence. Validate joins, product transforms, windows,
empty seals and fanout under P2 §8. An adapter is an operation with its
own contract. A schema migration additionally requires a checked
[mapping](GOL-Migration.md). Pin the checked plan outside GOLM. A changed
binding, implementation, roster, alias or dependency invalidates the plan
before reuse. A compatible source version alone cannot restore it.

## Graphs and protocols

| Projection | Cycle rule |
| --- | --- |
| Ontological | A nominal reference may point back. Check inheritance and finite inhabitance separately. |
| Deductive | Collapse only certified finite positive recursion into one pure fixed-point operation under P2 §5. |
| Compilation | Exact published imports form a DAG. Mutual contributors import a common published interface. |
| Execution | Include data, explicit order, control, scheduler, callback, retry dispatch and every possible implementation edge. |
| Effects | Include current writes to readers of the same normalized object, event emissions to subscribers and any implicit effect-triggered dispatch, including self-edges. |
| Scientific | Mechanism dependencies are data within a solver contract. The initial P2 causal profile remains acyclic within a slice. Simultaneous models need separate admission. |

Resolve aliases to authenticated physical identities before enforcing one
writer per port. Refuse unknown overlap. Include the union of possible
branches even when one invocation would choose a single branch. Require
strict rank increase on **every edge in execution ∪ effects**. Produce
dense ranks by repeatedly taking the least qualified ready action. Check
the exact vertex set and reconstruct edges before replaying that choice.
A valid ordering of an incomplete graph proves nothing about omitted routes.

For example, keep the v1 capture → inspect → save chain. Bind a new save
event to a subscriber that schedules capture. The event graph alone is
acyclic. Its union with the chain must fail. A read of an immutable prior
generation needs an independently admitted pin. An epoch change cannot
hide autonomous feedback. Require external initiation or a checked decrease
in a finite counter across epochs. A transport retry keeps the original
logical command identity and creates no fresh trigger.

For finite protocol states, model an operation by an admitted domain D
and a relation R from state to outcome and next state. For sequence A then B
require every reachable successful A state in D(B), compose on success
and propagate terminal failures explicitly. For choice check each enabled
branch and take their union. Reject a reachable state with no allowed
outcome. Check actual writes against the declared frame and each concrete
effect against the capability bound. Permit parallel scheduling only for
disjoint write/read and write/write footprints in both directions and
independent observable effects, or a separately proved commutation law.
Join all actual data, control and historical obligations, including losing
candidates and failed branches. Enforce P2 §3 again at transfer and release.

## Mode-specific contracts

| Mode | Additional admission and failure condition |
| --- | --- |
| Additive | Tagged union in producer and occurrence order. Preserve equal payloads from distinct occurrences. Collapse only identical retries of one immutable command. Conflicting reuse fails. |
| Exclusive | Require exactly one match per required slot under a pinned selector on the complete roster. Reject ties, even for equal outputs. |
| Ordered | Declare order for all interfering steps. Validate each intermediate value, protocol state and flow. A name tie-break cannot resolve a write conflict. |
| Replacement | Bind predecessor, successor and authority. Require acceptance of every promised input, result refinement, no new effects, preserved invariants, guards and protocol guarantees. Invalidate downstream plans. Use migration for state changes. |
| Ensemble | Require common population, estimand, units, calibrated meaning, dependence model, weights, missingness rule, arithmetic, tie order and random tape. Reject mixing logical evidence, retrieval scores and probabilities as one scale. |
| Coupled | One pure operation consumes all equations and inputs. Pin solution semantics, existence and selection, intervention rules if applicable, algorithm, error criterion, iteration bound and failure outcome. No callback effects. Unsupported solver evidence blocks the requested claim. |

For a simultaneous linear example x = ay + c and y = bx + d, require
1 − ab ≠ 0 for unique unconstrained solutions. At ab = 1 there are no
solutions when c + ad ≠ 0 and infinitely many otherwise. At a = b = 2,
c = d = 0 the unique solution is zero while iteration from (1,1) diverges.
Check solution and algorithm separately. Neither certifies causal identification.

## Feedback and correction

A scientific operation uses the tagged records of P2 §7. Require a model
pin, root occurrences, assumptions, population, result kind, diagnostics,
uncertainty and a declared inference mode. For upstream state U with law
q(u) = p(u|X), use h(v|u) = p(v|u,X) and L(Y|u,v) = p(Y|u,v,X).
Omitting X in computation requires independently justified conditional
independences. For disjoint likelihood contributions the finite target is

```text
m₀(u) = 1
mη(u) = sum_v h(v|u) L(Y|u,v)^η                    for 0 < η ≤ 1
Pη(u,v) = [q(u) mη(u) / (sum_w q(w)mη(w))] · [h(v|u)L(Y|u,v) / m₁(u)]
```

Require finite positive denominators on required support. Default cut
(η = 0) keeps U invariant when Y changes. Semi-modular feedback requires
0 < η < 1, an approved parameter, separate tuning observations, sensitivity
grid, auxiliary model and explicit permit. Joint inference (η = 1) requires
one coherent reviewed model and common evidence manifest. Count stochastic
roots once. Overlap requires an explicit joint measurement and selection
model. Reject a feature derived from an identity-dependent estimate as
fresh independent support for that identity. Compare all three modes on a
two-state finite table against external enumeration. With uniform q and h
and likelihood rows (1,1) and (1/4,1/4), the second U state has mass
1/2, 1/3 and 1/5 at η = 0, 1/2 and 1. Also vary the second row to
(1,1/4). At η = 1/2 its factor must be 3/4, whereas tempering its
average would give √(5/8). Check η = 1 against direct normalization of
the original generative model. Compare laws across runs. Test duplicate roots
through a transformed feature and a zero downstream normalizer.

Record each influence as input revision → consumer revision, tagged with
kind, site and group. Separate logical, probabilistic, causal, associative,
provenance and execution edges. Only logical supports use conjunctive
ordered premises and disjunctive alternatives. Retain selector
versions even for empty matches. Revision ancestry is well-founded. Record
recursive dependencies within a single certified generation. A correction
invalidates affected contracts via old and new membership and reverse
dependencies. Rebuild the affected projection when coverage is uncertain.
Exclude fresh receipt IDs, timestamps and run IDs from convergence. Check
effective obligations and influences. Issue custody once at acceptance.
Invalidation grants no effect. The host owns storage, replay scheduling,
confinement and current authority.
