# Reusable contextual tasks (native Linux)
Run `ternscript run examples/context_tasks/main.tern --profile size`.
Two instances of worker each own a copied Int argument and their scalar locals.
A collector awaits two results in a group-local channel. Expected 60 then 0.
The 1000 ms group deadline includes all cooperative steps.
No threads, detached work, blocking database/network calls or heap frames.
