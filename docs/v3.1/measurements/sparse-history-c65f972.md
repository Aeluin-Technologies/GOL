# Retained history diagnostic

[Raw rows](sparse-history-c65f972.csv) compare the debug example
`sparse_updates` on c09b2e8 (old) and c65f972 (new). Each of six
pairs includes fresh program compilation, repeated rebuild with reused
definitions and retained history for the same seven cuts. Execution order
alternates. Each binary also exercises refusal on a failed join. Times
include replay. The work counter measures metered polls, not CPU cycles.

Median retained wall time across these six observations dropped from
59.26 ms to 23.94 ms. The newer rebuild with reused definitions took
18.05 ms. Retained work fell from 22,286 to 15,814 polls. Every failed
join exhausted the four-million-unit ceiling. The sample is too small
for tail claims, excludes live admission and storage, and gives no
evidence of an end-to-end production speedup. Preserve all rows,
including adverse results, when extending this experiment.
