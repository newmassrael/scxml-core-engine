// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The server program `upgrade_foreign`, generated from tests/server/deployments/upgrade_foreign and run as the
//! process a scenario starts.

fn main() -> std::process::ExitCode {
    sce_server_suite::servers::upgrade_foreign::program::main()
}
