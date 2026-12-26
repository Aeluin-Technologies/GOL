# GOLP v1 evidence transport

GOLP carries opaque canonical bytes. The authenticated envelope must cover
the entire manifest, including scope and ordering. The caller supplies
the expected tenant, revision and usage domain independently. A page ID or
manifest alone is never authorization. The host checks current permissions,
pins, history completeness and live revisions after decoding.

The manifest is the ASCII prefix GOLP, byte 1, 32 scope bytes, a big-endian
u32 payload length and exactly ceil(length / 32768) 32-byte addresses.
Length is 1 through 8388608. No padding or extensions. The scope is SHA-256
over ASCII GOLP.scope.v1 followed by three nonempty components in the order
above, each prefixed by a big-endian u16 byte count. Each page address is
SHA-256 over ASCII GOLP.page.v1, the scope digest and page data. All but
the last page contain 32768 bytes. Equal pages in the same scope share
storage. Ordered references retain repeated occurrences.

Store pages durably before publishing a root. Require create-only storage
or verify identical existing contents. Limit reads before buffering,
keep data private, and pin pages across retries, backup and recovery.
Deletion requires proving no durable or in-flight reference remains.
A missing or invalid page makes the evidence unavailable. A failed
reader cannot resume. Hosts must never use a reconstructed prefix.

## Measurement

[Actions run](https://github.com/Aeluin-Technologies/GOL/actions/runs/51593841954)
tested merge tree af9bce7d2c33af3d489fef061824ebd49e04bfc5 on an AMD EPYC
7763 runner with rustc 1.98.1 in release mode. The evidence-scaling artifact
contains runner metadata and scaling.csv with SHA-256
9c32cf56eabd2bd7f1895de15df50691e7a6305e6243d5b82892fd520dc42bcb.
Run the evidence_scaling example with archive enabled. Each serial trial
rebuilds an in-memory BTreeMap and asserts byte-for-byte reconstruction.
Discard iteration zero and take nearest ranks 50, 95 and 99 of 100 trials.
Times are microseconds. The synthetic rows are precomputed 32-byte digests,
either unique or cycling every 256 entries.

| Rows | Input bytes | Root bytes | Unique issue p50/95/99 | Unique replay p50/95/99 | Repeating stored bytes |
| ---: | ---: | ---: | --- | --- | ---: |
| 256 | 8192 | 73 | 10.7/10.7/10.7 | 5.4/5.4/5.4 | 8192 |
| 4095 | 131040 | 169 | 177.4/188.7/193.6 | 95.0/104.1/111.7 | 65504 |
| 4096 | 131072 | 169 | 179.1/195.8/209.2 | 153.7/169.5/177.8 | 32768 |
| 4097 | 131104 | 201 | 167.7/178.4/181.4 | 96.5/105.6/108.9 | 32800 |
| 8192 | 262144 | 297 | 373.8/423.6/429.5 | 290.8/308.1/311.2 | 32768 |
| 16384 | 524288 | 553 | 700.7/709.9/722.1 | 354.0/365.3/373.5 | 32768 |

Unique pages require the entire input size in storage plus the manifest.
Repeated pages reduce storage but still require full replay. At 16384
repeated rows replay p50/95/99 was 650.7/672.1/766.4 µs. No signing,
storage I/O, network, authorization, contention or Ray overhead is included.
These results do not establish end-to-end throughput or production limits.
