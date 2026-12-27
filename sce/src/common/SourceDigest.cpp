// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

#include "common/SourceDigest.h"

// `SCE_RUNTIME_SOURCE_DIGEST`, written at build time by
// `sce/cmake/SourceDigest.cmake` into a directory only this source is given
// (see the digest block of `sce/CMakeLists.txt`). A build of these sources
// outside that project has no such header.
#if __has_include("SceRuntimeSourceDigest.h")
#include "SceRuntimeSourceDigest.h"
#endif

namespace SCE {

const char *sourceDigest() noexcept {
#ifdef SCE_RUNTIME_SOURCE_DIGEST
    return SCE_RUNTIME_SOURCE_DIGEST;
#else
    return "unavailable";
#endif
}

}  // namespace SCE
