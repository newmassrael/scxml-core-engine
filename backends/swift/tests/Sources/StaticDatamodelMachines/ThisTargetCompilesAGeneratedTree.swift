// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// The sources of StaticDatamodelMachines are the tree
// `tools/codegen/trees/swift-static-datamodel.toml` declares, which are not committed
// (docs/adr/0097, the amendment of 2026-12-16). The package's build tool plugin `MaterializeTree`
// writes the tree at the start of every build, and SwiftPM compiles the files of the target's root
// there. This file is the one source the target holds of its own, since SwiftPM refuses a target
// with none: it declares nothing, and no generated file of the tree has its name.
// `scripts/materialize.sh swift-static-datamodel` writes a copy of the tree into the checkout to be
// read, under `backends/swift/tests/Generated`, which no target compiles.
