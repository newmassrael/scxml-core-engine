// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

#pragma once

#include <cstddef>
#include <memory>
#include <optional>
#include <string>
#include <unordered_map>
#include <vector>

namespace SCE {

/**
 * @brief Abstract XML element interface
 *
 * Platform-agnostic XML element abstraction for multi-backend support.
 * Implementation: PugiXMLElement (all platforms)
 */
class IXMLElement {
public:
    virtual ~IXMLElement() = default;

    /**
     * @brief Get element tag name
     * @return Tag name (e.g., "state", "transition")
     */
    virtual std::string getName() const = 0;

    /**
     * @brief Get attribute value
     * @param name Attribute name
     * @return Attribute value, empty string if not found
     */
    virtual std::string getAttribute(const std::string &name) const = 0;

    /**
     * @brief Check if attribute exists
     * @param name Attribute name
     * @return true if attribute exists
     */
    virtual bool hasAttribute(const std::string &name) const = 0;

    /**
     * @brief Get all attributes as key-value pairs
     * @return Map of attribute names to values
     */
    virtual std::unordered_map<std::string, std::string> getAttributes() const = 0;

    /**
     * @brief Get the attribute names in document order
     *
     * `getAttributes()` is a hash map and forgets the order an author wrote;
     * a refusal that names "the attribute written beyond the first" needs it
     * (`validation/exactly-one-attribute`, as the code generator's frontend
     * reads roxmltree's ordered attributes).
     * @return Attribute names, first written first
     */
    virtual std::vector<std::string> getAttributeNames() const = 0;

    /**
     * @brief Get namespace URI
     * @return Namespace URI, empty string if no namespace
     */
    virtual std::string getNamespace() const = 0;

    /**
     * @brief Get all child elements
     * @return Vector of child elements
     */
    virtual std::vector<std::shared_ptr<IXMLElement>> getChildren() const = 0;

    /**
     * @brief Get child elements by tag name
     * @param tagName Tag name to filter
     * @return Vector of matching child elements
     */
    virtual std::vector<std::shared_ptr<IXMLElement>> getChildrenByTagName(const std::string &tagName) const = 0;

    /**
     * @brief Get text content
     * @return Every character-data child of the element (text and CDATA), in
     *         document order and without comments; the element's inner XML
     *         when it holds no character data at all
     */
    virtual std::string getTextContent() const = 0;

    /**
     * @brief Import node from another document
     * @param source Source element to import
     * @return true on success
     */
    virtual bool importNode(const std::shared_ptr<IXMLElement> &source) = 0;

    /**
     * @brief Remove this element from parent
     * @return true on success
     */
    virtual bool remove() = 0;

    /**
     * @brief Get parent element
     * @return Parent element, nullptr if root
     */
    virtual std::shared_ptr<IXMLElement> getParent() const = 0;

    /**
     * @brief Serialize child content to XML string
     * @return Serialized XML content (empty if no children)
     *
     * pugixml: Full XML structure preservation with pugi::xml_node::print()

     */
    virtual std::string serializeChildContent() const = 0;

    /**
     * @brief Serialize the element children only, each as serializeChildContent() writes it
     * @return The element children in document order, with the namespace
     *         bindings each one inherits declared on it; no character data
     *         between or around them. Empty when the element has no element child.
     *
     * The child markup of an inline `<content>` is these children
     * (XmlSerializationHelper::serializeContentBody), the reading sce-build's
     * `content_body` gives the generated machines.
     */
    virtual std::string serializeElementChildren() const = 0;

    /**
     * @brief Byte offset of the element's tag name in the text the document was read from
     * @return The offset of the first byte of the name as written, its prefix
     *         included (just after the `<` that opens the element), in the
     *         document's text after XInclude and template expansion: the
     *         coordinate space of `SCXMLParser::documentPositions()`, which
     *         maps it to the author's file, row and column. Empty for an
     *         element built in memory rather than read from text.
     */
    virtual std::optional<std::size_t> getSourceOffset() const = 0;
};

}  // namespace SCE
