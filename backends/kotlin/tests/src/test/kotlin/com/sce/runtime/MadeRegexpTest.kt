// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A text made a regular expression at run time (`regexp(t)`, docs/adr/0149, D3): the
// text where it is an I-Regexp within the bound of states, and otherwise the failure
// of the name every lane gives it, which the machine raises as error.execution.

package com.sce.runtime

import com.sce.forge.runtime.AlgorithmError
import com.sce.forge.runtime.AlgorithmResult
import kotlin.test.Test
import kotlin.test.assertEquals

class MadeRegexpTest {

    @Test
    fun `a text that is a regular expression within its states is made one`() {
        assertEquals(AlgorithmResult.Ok("a+(b|c)"), IRegexp.made("a+(b|c)", 1024))
    }

    @Test
    fun `a text that is no regular expression fails invalid-regexp`() {
        assertEquals(AlgorithmResult.Failed(AlgorithmError.InvalidRegexp), IRegexp.made("(a", 1024))
        assertEquals("invalid-regexp", AlgorithmError.InvalidRegexp.contractName)
    }

    @Test
    fun `a regular expression past its states fails regexp-too-large`() {
        assertEquals(AlgorithmResult.Failed(AlgorithmError.RegexpTooLarge), IRegexp.made("abcd", 4))
        assertEquals(AlgorithmResult.Ok("abc"), IRegexp.made("abc", 4))
        assertEquals("regexp-too-large", AlgorithmError.RegexpTooLarge.contractName)
    }
}
