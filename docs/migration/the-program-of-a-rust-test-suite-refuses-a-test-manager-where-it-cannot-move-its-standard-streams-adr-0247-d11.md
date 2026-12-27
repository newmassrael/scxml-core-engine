# The program of a Rust test suite refuses a test manager where it cannot move its standard streams (ADR 0247, D11)

A program started with `--managed` keeps its standard streams for the protocol and moves them out of reach of the system
adapter it is linked with. It can do so on a POSIX system alone. On any other, Windows among them, it used the two where
they stood, so a line that the adapter or a library printed broke the stream of the run. It now refuses there.

## Who it concerns

Who builds a generated Rust suite for Windows and has a test manager run it. A program on Linux, macOS or another POSIX
system answers as before, and so does the runner's own command line, on every system.

## What to do

Run the suite's program on a POSIX system. A program that refuses writes no frame, says
`--managed: platform-unsupported: …` on its standard error and ends with status 2, so a manager that follows
docs/adr/0247, D7, concludes `no-hello`, a failure of the test system. The runner with `--trace-dir` and `--log-dir` and
the library functions (`run_suite`, `run_suite_with_traces`) run on Windows as they did.
