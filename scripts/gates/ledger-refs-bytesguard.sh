#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: none
#
# What the ledger docs/sce-ledger/bytesguard claims of the tree holds: every section
# that expects code or a test is bound to some, every file a section binds cites it,
# and every cite in the trees the ledger enrols names a section that binds the file.
#
# `ledger-citations` asks the same of every ledger, and more, in two minutes that
# only hosted CI spends, after a landing. This is the one question whose answer a
# change of one ledger moves, asked of that ledger alone.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
source "$SCE_REPO_ROOT/scripts/lib/ledger_validator.sh"

sce_ledger_code_refs docs/sce-ledger/bytesguard
