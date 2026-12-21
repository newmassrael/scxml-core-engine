/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * The microstep, compiled as C into the library `sce_c_engine`
 * (docs/adr/0224): its body is sce/engine/procedures_microstep.h, the part of
 * the one body every machine reaches, which C++ reads too (docs/adr/0242, the
 * amendment of 2026-12-21).
 */

#include <sce/engine/procedures_microstep.h>
