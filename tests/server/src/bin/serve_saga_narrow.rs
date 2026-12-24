// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The server program `saga_narrow`, generated from tests/server/deployments/saga_narrow and run as the
//! process a scenario starts.

fn main() -> std::process::ExitCode {
    sce_server_suite::servers::saga_narrow::program::main()
}
