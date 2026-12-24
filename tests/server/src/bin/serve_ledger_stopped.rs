// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The server program `ledger_stopped`, generated from tests/server/deployments/ledger_stopped and run as the
//! process a scenario starts.

fn main() -> std::process::ExitCode {
    sce_server_suite::servers::ledger_stopped::program::main()
}
