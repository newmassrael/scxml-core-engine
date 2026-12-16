# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""The tests of the machines ``scripts/materialize.sh python-static-datamodel``
generates, which are written into ``generated/`` beside this marker.

A ``datamodel="sce-static"`` machine imports each algorithm it calls as a
sibling module (``from . import days_in_month``), the way a forge kind imports
another, so the machines and the algorithms are modules of one package,
``integration.static_datamodel.generated``. That directory holds nothing else,
and nothing in it is committed: it is a namespace package, with no marker of
its own, so that every file there is one the generator wrote and a cached
regeneration can replace the directory's modules whole. This marker and the
tests are the files of this directory written by hand.
"""
