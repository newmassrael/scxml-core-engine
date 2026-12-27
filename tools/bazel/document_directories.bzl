# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The documents a package below the root gives the trees of the root package, one
# target a directory (docs/adr/0237, step b). The root's `glob` reaches no file of a
# package below it, and a target for each directory moves only the trees that are
# given that directory when a document of it is edited.

def label_part(text):
    """`text` as a part of a target's name: each character no name of ours holds is `_`."""
    return "".join([c if c.isalnum() or c == "_" else "_" for c in text.elems()])

def document_directories(above):
    """Gives the root package each directory in `above` whole, as the target its path names.

    Args:
        above: the directory of this package that holds them, by its path in it.
    """
    depth = above.count("/") + 1
    directories = {
        path.split("/")[depth]: None
        for path in native.glob([above + "/*/**"], allow_empty = False)
        if path.count("/") > depth
    }
    for directory in directories:
        path = "%s/%s" % (above, directory)
        native.filegroup(
            name = label_part(path),
            srcs = native.glob([path + "/**"], allow_empty = False),
            visibility = ["//:__pkg__"],
        )
