# Private finite projection repair

This refinement of [fixed-template repair](GOL-Reasoning.md#repair-under-fixed-templates-and-keys)
applies only within one single-carrier `audit_projected` invocation.
The static history algorithm is unchanged. No dictionary ordinal, receipt,
authority, projection or derived model escapes. The host still authenticates
the entire plan and reauthorizes the accumulated historical dependencies at
every cut. Timing, errors and cancellation require the same protection.

Recheck the original nominal view, typed inverse, coverage, constants,
complete signed facts and specialized schema at each cut. Require equality
of names for every shared key and equality of keys for every shared name.
If either fails, derive afresh before replay. A common ordinal alone is
insufficient. Template constants must remain present. Every variable is
bound by a positive relational occurrence in its signed channel. Thus a
retired nonconstant member in a witness must originate in some removed
base tuple. Conversely no new member can occur in an enabled substitution
without an input introducing it.

For a compatible predecessor F, traverse the canonical witnesses in order
of increasing checked rank. Retain a base exactly when still present and a
derived row exactly when all chosen premises survived. Call this set S.
Strict descent proves by induction that every retained row belongs to every
successor model. In particular removing the sole anchor of a cycle invalidates
the cycle even if alternative edges still exist.

Keep precisely the old origins U₀ whose premises all lie in S. Include each
origin even when its head lost its chosen proof. Since S is contained in F
and bindings are compatible, saturation of F covers all matches on S.
Use the same fresh frontier Δ₀ = (B′ ∪ heads(U₀)) ∖ S and semi-naive
repair as the static algorithm. With a nonempty frontier, recompute *all*
ranks and tie winners. Without a frontier, S is closed and contains B′.
Every surviving canonical proof is intact, and every proof on S was
available in F. A smaller depth or earlier tied origin would contradict
the checked predecessor minimum. Replay the entire candidate independently
in both cases. Quota exhaustion aborts the call.

The [Verus harness](../../rust/proofs/knowledge.rs) checks the executable
premise decision, soundness by rank induction and the empty-frontier
least-model argument. The abstraction requires the actual checked rules,
ranks, witnesses and binding compatibility. It does not verify Rust map
traversal, lowering, allocation, authorization or tie ordering. Differential
tests compare all rows, depths, chosen origins and alternatives with cold
derivation. Their per-step oracle budgets do not extend the public limit.
