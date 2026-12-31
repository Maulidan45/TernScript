# Alpha.33 vs alpha.34 light local workload
One client x128 requests per worker setting, three alternating baseline/
candidate pairs. Raw trial JSON and calculated summary included.
`python3 benchmarks/dispatcher_report.py benchmarks/dispatcher-light --clients 1`
recomputes the report. Baseline compiler/runtime identical to the ones
used in ../dispatcher-comparison. No overlapping tests or compiles.
Serial reference (one worker) was unchanged; active-channel wake affects
parallel modes only. This is not general production performance evidence.
