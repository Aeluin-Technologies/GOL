# Static GOLD version 2

This is the P2.2 inner rule object for a single finite signed program.
It carries no deployment authority. Keep GOLC publication, instance binding
and export disabled until their own authentication gates pass. The object
is private to the same admitted input scope as the source, including length,
diagnostics, timing and digest.

## Encoding

All unsigned integers use fixed-width big-endian encoding. In order:

1. Four ASCII bytes GOLD and one version byte 2.
2. Required u32 capabilities, exactly 7. Bit 0 requires signed relations,
   bit 1 requires static nominal carriers and bit 2 requires complete support
   replay. No other bit or subset is supported.
3. A u32 byte count followed by at most 65,536 bytes of UTF-8 canonical
   source in the [profile 1 spelling](rules.md). This is the typed logical
   program. No declaration or signature can be inferred from a physical plan.
   Each input and output has both evidence channels, ordered argument domains
   and their complete static membership. Variable names are significant.
   Rule name and substitution determine every individual premise, including
   occurrences which coincide at run time.
4. A u16 clause count, followed in lexical rule-name order by one u8 body
   length per clause and one three-byte access descriptor per body occurrence
   in checked literal order. The bytes are arity, constant mask and previously
   bound variable mask. Argument zero is the least significant bit. A variable
   is previously bound if it appeared in an earlier occurrence of the same
   clause. Repeated positions in a single occurrence do not bind one another
   for lookup. Resolve repeated positions during matching. Bits outside arity
   are zero. The descriptors describe possible access for canonical replay.
   A delta join in a different order computes its own bindings.

The maximum image is 262,144 bytes. No optional fields, padding or suffix.
The block commitment is SHA-256 over the complete image including typed
prefix and version. The authenticated outer manifest must separately bind
that digest, the owner, declaration, kind, length, authority and compiler
profile. An approved external pin is mandatory on decode. A different valid
program with a different required owner cannot be substituted using this
inner digest as an authorization decision.

## Verification obligations

Before parsing, check the image bound, typed prefix and exact capabilities,
require a matching external digest, and check the source length before
slicing. Parse the bounded source, check every declaration, nominal signature,
occurrence, range restriction and head, and rederive the canonical bytes.
Compare the entire image. Only then return an in-memory template. No allocation
is driven by supplied descriptor counts. This check is linear in encoded
size plus the ordered-map costs of source checking. It never enumerates a
domain product. Old readers must reject these bytes, and the sparse reader
must reject profile 1 even if independently pinned. Test exact fixtures from
a distinct byte construction, mutations with refreshed pins, truncation,
trailing data, reordered declarations, input fraud, future bits, sign changes,
and maximum arity. A sign change can be canonical under a different approved
pin and must fail under the original one. An inconsistent descriptor must
fail even with a recomputed pin. No parser feature is required for archive-only replay.
This step grants no project publication capability.
