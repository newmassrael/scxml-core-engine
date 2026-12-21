/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * The general walk, compiled as C into the library `sce_c_engine`
 * (docs/adr/0224): its body is sce/engine/procedures_general_walk.h, which
 * C++ reads too (docs/adr/0242, the amendment of 2026-12-21). The procedures
 * of Appendix D it carries out over the tables are
 * §scxml-D-getEffectiveTargetStates, §scxml-D-findLCCA,
 * §scxml-D-getTransitionDomain, §scxml-D-computeExitSet,
 * §scxml-D-getProperAncestors, §scxml-D-addAncestorStatesToEnter and
 * §scxml-D-computeEntrySet, with the default entry of a compound state
 * (§scxml-3.3.2).
 */

#include <sce/engine/procedures_general_walk.h>
