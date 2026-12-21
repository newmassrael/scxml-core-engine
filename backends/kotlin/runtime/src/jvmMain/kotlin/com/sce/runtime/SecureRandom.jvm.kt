// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package com.sce.runtime

import java.security.SecureRandom

/** The JVM's `SecureRandom`, seeded from the operating system. */
private val secureRandom = SecureRandom()

/** [count] bytes of [secureRandom]. */
internal actual fun secureRandomBytes(count: Int): ByteArray = ByteArray(count).also(secureRandom::nextBytes)
