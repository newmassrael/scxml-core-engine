# A system adapter in Rust is woken as its run is stopped (ADR 0247, D6)

`Stop::on_stop(wake)` calls `wake` as the stop of a run is raised, by which a system adapter that waits for a socket or a
channel leaves its wait at once.

## Who it concerns

Who writes a `SystemAdapter` in Rust that waits on a real clock. The other six backends have no such call.

## What to do

Nothing has to change. An adapter that looks at the stop in short steps while it waits needs them no longer: it registers
the call that wakes it before the wait. `on_stop` answers a `StopCallback`, which takes the call back as it is dropped, so
hold it for the length of one wait.
