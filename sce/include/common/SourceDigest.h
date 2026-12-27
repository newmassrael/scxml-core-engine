// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Which SCE a program is built from: the digest of the sources of the C++
// runtime, by which a record this runtime writes names its producer
// (SCE_WIRE_CONTRACTS.md, policy 2).

#ifndef SCE_CPP_COMMON_SOURCE_DIGEST_H
#define SCE_CPP_COMMON_SOURCE_DIGEST_H

namespace SCE {

/// The digest of the sources this library was built from, the files under `sce/`:
/// a SHA-256 in lower-case hex. Two builds of the same sources answer the same
/// digest whatever commit, checkout or machine they were made at, and an edit to any
/// of them moves it.
///
/// `unavailable` where the build took none, which is every build of these sources
/// outside their own project (`sce/CMakeLists.txt`): the honest answer, where a
/// digest made up in its place would name a producer that is none.
const char *sourceDigest() noexcept;

}  // namespace SCE

#endif  // SCE_CPP_COMMON_SOURCE_DIGEST_H
