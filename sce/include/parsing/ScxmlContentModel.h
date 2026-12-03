// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

#pragma once

#include "parsing/IXMLElement.h"
#include "parsing/PositionMap.h"
#include "parsing/SemanticError.h"

#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace SCE::parsing {

// The content model of every SCXML element: which children it takes, how
// many of each, which pairs exclude each other, which order it keeps, and
// the children a statechart's root holds at least one of.
//
// The table is `sce/src/parsing/scxml_content_model.json`, compiled into
// this library at build time (`sce/cmake/EmbedText.cmake`) from the same
// file sce-build compiles in (`sce-build/src/scxml_content_model.rs`), so
// the two engines judge one table and refuse the same documents. What the
// table holds, and why, is that module's to say; this one reads it and
// judges a document by it in the order the Rust judge does, so the records
// come out alike and in the same order.
class ScxmlContentModel {
public:
    // How many children of one name an element takes.
    enum class Occurs {
        Any,
        AtMostOne,
        Once,
    };

    // What an element's children are.
    enum class Children {
        // The listed children, and no other element of the SCXML namespace.
        Only,
        // Any number of each executable content element, and the listed ones.
        ExecutableContentAnd,
        // A value carried as written, which is not judged.
        Value,
    };

    struct Child {
        std::string name;
        Occurs occurs;
    };

    struct Element {
        std::string element;
        Children children;
        std::vector<Child> listed;
        std::vector<std::pair<std::string, std::string>> exclusive;
        std::vector<std::pair<std::string, std::string>> before;
        std::vector<std::string> holdsOneOf;
    };

    // The table this library was built with, read once.
    static const ScxmlContentModel &table();

    // Read a table from its JSON text. Throws `std::runtime_error` on a text
    // that is not one (the shape sce-build's reader holds the file to).
    static ScxmlContentModel fromJson(std::string_view text);

    const std::vector<std::string> &executableContent() const noexcept {
        return executableContent_;
    }

    const std::vector<Element> &elements() const noexcept {
        return elements_;
    }

    // The model of the element of this local name, or null for a name the
    // namespace does not define.
    const Element *find(std::string_view element) const;

    // How many children named `name` `model` takes; empty when it takes none.
    std::optional<Occurs> occurs(const Element &model, std::string_view name) const;

    // The local name of every child `model` takes, executable content first
    // where it takes it.
    std::vector<std::string> takes(const Element &model) const;

    // Every element that takes a child named `name`, in table order.
    std::vector<std::string> takenBy(std::string_view name) const;

private:
    std::vector<std::string> executableContent_;
    std::vector<Element> elements_;
};

// The breaches of the content model at and below `root`, a statechart's
// `<scxml>` (this engine reads no other kind of document), in document
// order: what an element lacks at its own tag before what it holds. Each
// record stands at its tag's author position, read through `positions`.
std::vector<SemanticOutsideContentModel> outsideContentModel(const std::shared_ptr<IXMLElement> &root,
                                                             const PositionMap &positions);

// The refusal of a document whose content model is broken: every record at
// once, so the parser records each as a diagnostic of its own, as the Rust
// pipeline emits one record per breach. Not a diagnostic itself; `what()`
// is the first record's message and how many follow it.
class ContentModelRefusal : public std::runtime_error {
public:
    explicit ContentModelRefusal(std::vector<SemanticOutsideContentModel> records);

    std::vector<SemanticOutsideContentModel> &records() noexcept {
        return records_;
    }

    const std::vector<SemanticOutsideContentModel> &records() const noexcept {
        return records_;
    }

private:
    std::vector<SemanticOutsideContentModel> records_;
};

// Throw `ContentModelRefusal` when `outsideContentModel` finds any breach.
void refuseOutsideContentModel(const std::shared_ptr<IXMLElement> &root, const PositionMap &positions);

}  // namespace SCE::parsing
