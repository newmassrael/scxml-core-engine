// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The suite image (docs/adr/0242, D3; docs/SCE_SUITE_IMAGE.md): the binary
// form a test suite's documents are read into, and its reader. The types here
// mirror the generator's `sce-build/src/suite_image`; every number an image
// holds is checked to name what is there before any of it is used, and an
// image of another version or with a byte past its end is refused whole.

#ifndef SCE_CPP_TEST_IMAGE_H
#define SCE_CPP_TEST_IMAGE_H

#include <cstddef>
#include <cstdint>
#include <optional>
#include <set>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace SCE::Test::Image {

/// What an image that is not one of the version read here, or names what is
/// not there, is refused with.
class ImageError : public std::runtime_error {
public:
    explicit ImageError(const std::string &what) : std::runtime_error("not a suite image: " + what) {}
};

inline constexpr char MAGIC[8] = {'S', 'C', 'E', '-', 'I', 'M', 'G', '\0'};
inline constexpr std::uint16_t VERSION = 1;
/// The deepest nesting of instructions, statements, blocks and matchers a
/// reader follows.
inline constexpr std::size_t MAX_DEPTH = 256;
/// The deepest selection a reader follows.
inline constexpr std::size_t MAX_SELECTION_DEPTH = 64;

/// A 128-bit integer in two's complement, as the image writes it.
struct Wide {
    std::uint64_t low = 0;
    std::uint64_t high = 0;
};

/// The width and signedness a value is computed at: `kind` 0 bool, 1 unsigned
/// and 2 signed integer, 3 float, 4 text, 5 bytes, 6 any other value.
struct Class {
    std::uint8_t kind = 0;
    std::uint8_t bits = 0;
};

enum class Op : std::uint8_t {
    Bool,
    Int,
    Real,
    Text,
    Bytes,
    Null,
    Name,
    Field,
    Payload,
    Member,
    Index,
    Utf8,
    Unary,
    Binary,
    Concat,
    Choose,
    Otherwise,
    Total,
    Checked,
    Len,
    Round,
    Floor,
    Call,
    EmptyList,
    Record,
    Bounded,
    Guarded,
    Subject,
    Parameter,
    List,
    Variant,
    Apply,
    Replaced,
};

struct Stmt;

/// One instruction. The operands it holds, in order, are `args`; a record's
/// member names are `names`, one for each of them.
struct Instr {
    Op op = Op::Null;
    /// The class of the value (of the operands, for a binary operator).
    Class cls;
    /// The class a binary operator answers.
    Class result;
    /// The number of the operator.
    std::uint8_t code = 0;
    /// The value of a `bool`.
    bool flag = false;
    /// The value of an integer.
    Wide number;
    /// The capacity of `bounded`, the index of `replaced`.
    std::uint32_t count = 0;
    /// A text, a name, a real, a member, a unit or a variant.
    std::string text;
    std::vector<std::uint8_t> octets;
    std::vector<std::string> names;
    std::vector<Instr> args;
    /// The statements a guarded condition runs where it fails.
    std::vector<Stmt> failed;
};

enum class StmtOp : std::uint8_t {
    Assign,
    Append,
    Clear,
    Log,
    SetVerdict,
    StartTimer,
    StopTimer,
    DynamicError,
    Raise,
    Receiving,
    ConditionFailed,
    BindMessage,
};

/// How a timer is started.
enum class TimerStart : std::uint8_t { Default, Micros, Seconds };

/// One statement. `args` are the instructions it holds, in order.
struct Stmt {
    StmtOp op = StmtOp::BindMessage;
    std::uint8_t verdict = 0;
    TimerStart start = TimerStart::Default;
    /// The capacity of an append, the number of a failed `<if>`.
    std::uint32_t number = 0;
    Wide micros;
    /// A label, a timer, a reason.
    std::string text;
    /// The message of a raised error.
    std::string detail;
    std::vector<Instr> args;
    /// Run where an append is full; the statement of a receiving.
    std::vector<Stmt> body;
    /// Run where an expression of a receiving fails.
    std::vector<Stmt> otherwise;
};

struct Message {
    std::string unit;
    std::string event;
    std::vector<Instr> args;
};

enum class ContentOp : std::uint8_t { Statement, If, Send, Foreach };

struct Arm;

/// One step of a block of executable content.
struct Content {
    ContentOp op = ContentOp::Statement;
    Stmt statement;
    std::vector<Arm> arms;
    /// The `<else>` of an `<if>`, the body of a `<foreach>`.
    std::vector<Content> body;
    std::string port;
    Message message;
    std::string item;
    std::optional<std::string> index;
    /// The list of a `<foreach>`, one instruction.
    std::vector<Instr> list;
};

using Block = std::vector<Content>;

struct Arm {
    Instr condition;
    Block body;
};

struct TemplateRef {
    std::string alias;
    std::string unit;
    std::string event;
    std::vector<std::string> args;
    std::optional<std::uint32_t> octets;
};

enum class BranchKind : std::uint8_t { Receive, Timeout, Done };

struct Branch {
    BranchKind kind = BranchKind::Receive;
    /// The port, the timer or the PTC.
    std::string name;
    std::optional<TemplateRef> templateRef;
};

struct StateProgram {
    std::vector<Block> entry;
    std::vector<Block> exit;
};

struct TransitionProgram {
    /// The `cond`, at most one.
    std::vector<Instr> condition;
    /// The values a receive branch matches its template with.
    std::optional<std::vector<Instr>> matched;
    std::optional<Branch> branch;
    std::vector<Stmt> take;
    Block content;
};

struct Variable {
    std::string id;
    /// The value it starts at, none for a module parameter.
    std::vector<Instr> start;
    /// The number of the type a module parameter is read by, none for a variable
    /// that starts at a value.
    std::optional<std::uint32_t> parameter;
};

struct Program {
    std::vector<Variable> variables;
    std::vector<StateProgram> states;
    std::vector<TransitionProgram> transitions;
};

enum class MatcherOp : std::uint8_t {
    True,
    Compare,
    Count,
    Template,
    Absent,
    Present,
    AbsentOr,
    Case,
    All,
    Any,
    Not,
};

/// The tests a matcher makes. `operands` holds the position first; for a
/// comparison the value compared with second; for another template its
/// parameters after the position.
struct Matcher {
    MatcherOp op = MatcherOp::True;
    std::uint8_t comparison = 0;
    std::uint32_t count = 0;
    bool characters = false;
    /// The unit of another template, the variant of a union's case.
    std::string name;
    std::vector<Instr> operands;
    std::vector<Matcher> parts;
};

struct Template {
    std::string name;
    std::uint32_t type = 0;
    std::vector<std::pair<std::string, std::uint32_t>> parameters;
    Matcher matcher;
    /// The value it sends, at most one.
    std::vector<Instr> value;
};

struct IntType {
    std::uint8_t bits = 0;
    bool isSigned = false;
};

enum class TypeKind : std::uint8_t { Bool, Int, Float, Text, Bytes, Enum, Record, Union, Optional, List };

struct Variant {
    std::string name;
    Wide value;
};

struct UnionCase {
    std::string variant;
    Wide value;
    std::optional<std::uint32_t> record;
};

/// A type descriptor. A descriptor names only descriptors before it.
struct Type {
    TypeKind kind = TypeKind::Bool;
    /// The integer of an integer, or the underlying of an enum.
    IntType integer;
    /// The width of a float.
    std::uint8_t bits = 0;
    /// The most bytes of a text or byte string, elements of a list.
    std::uint32_t max = 0;
    std::string name;
    bool strict = false;
    std::string tag;
    std::uint32_t tagEnum = 0;
    std::uint32_t element = 0;
    std::vector<Variant> variants;
    std::vector<std::pair<std::string, std::uint32_t>> fields;
    std::vector<UnionCase> cases;
};

enum class ValueKind : std::uint8_t { Bool, Integer, Text, Bytes, Variant };

struct Value {
    ValueKind kind = ValueKind::Bool;
    bool flag = false;
    Wide number;
    std::string text;
    std::vector<std::uint8_t> octets;
};

struct State {
    std::string name;
    std::uint16_t parent = 0;
    std::uint16_t lastDescendant = 0;
    std::uint16_t kindInitial = 0;
};

struct History {
    std::string name;
    std::uint16_t deepParent = 0;
    std::uint16_t defaultTransition = 0;
};

struct Transition {
    std::uint16_t flagsSource = 0;
    std::uint16_t targets = 0;
};

struct Bounds {
    std::uint32_t configuration = 0;
    std::uint32_t enabled = 0;
    std::uint32_t historyDefaults = 0;
    std::uint32_t depth = 0;
    std::uint32_t entryWalk = 0;
};

/// An `<invoke>` of a PTC, in the state that creates it (P9).
struct Invocation {
    std::uint16_t state = 0;
    std::string ptc;
};

struct Component {
    std::string name;
    std::vector<std::string> events;
    std::vector<State> states;
    std::vector<History> histories;
    std::vector<Transition> transitions;
    std::vector<std::uint16_t> pool;
    std::uint16_t initial = 0;
    Bounds bounds;
    /// The microsteps a macrostep of the component is cut at.
    std::uint32_t ceiling = 0;
    std::vector<Invocation> invocations;
    std::vector<std::uint16_t> firstWritten;
    std::vector<std::uint16_t> triggers;
    std::vector<std::uint16_t> triggerEvents;
    Program program;
};

struct Endpoint {
    std::string component;
    std::string port;
};

struct PortMessage {
    /// The record's name in the test log, and the event its schema declares.
    std::string name;
    std::string event;
    std::uint32_t record = 0;
};

struct MapParameter {
    std::string name;
    std::uint32_t type = 0;
    /// The module parameter it is given by, or none where `value` is it.
    std::optional<std::string> moduleParameter;
    std::optional<Value> value;
};

struct SystemPort {
    std::string id;
    std::vector<PortMessage> inputs;
    std::vector<PortMessage> outputs;
    std::optional<std::uint32_t> octetsIn;
    std::optional<std::uint32_t> octetsOut;
    std::vector<MapParameter> parameters;
};

struct ComponentType {
    std::uint32_t component = 0;
    std::vector<std::string> ports;
    std::vector<std::pair<std::string, std::uint32_t>> capacities;
    std::vector<std::string> timers;
};

struct Configuration {
    std::string name;
    std::uint32_t mtc = 0;
    std::vector<std::pair<std::string, std::uint32_t>> ptcs;
    std::vector<ComponentType> componentTypes;
    std::vector<std::pair<Endpoint, Endpoint>> connections;
    std::vector<std::pair<Endpoint, std::string>> mappings;
    std::vector<std::string> moduleParameters;
    std::vector<SystemPort> systemPorts;
};

struct TestCase {
    std::string name;
    std::optional<std::string> description;
    std::uint32_t configuration = 0;
};

struct ModuleParameter {
    std::string id;
    std::uint32_t type = 0;
    std::optional<Value> defaultValue;
    std::optional<std::string> description;
    bool secret = false;
};

struct Feature {
    std::string name;
    std::vector<std::string> requiredFeatures;
};

/// A selection over the suite's features: one of them, all of the parts, or
/// any of them.
struct Selection {
    std::uint8_t kind = 0;
    std::uint32_t feature = 0;
    std::vector<Selection> parts;
};

struct Execute {
    std::uint32_t testCase = 0;
    std::optional<std::int64_t> guard;
    std::optional<std::uint32_t> maxRounds;
    std::optional<Selection> selection;
};

struct Suite {
    std::string name;
    std::optional<std::string> version;
    std::vector<ModuleParameter> parameters;
    std::vector<Feature> features;
    std::vector<Execute> executes;
};

struct SuiteImage {
    std::string generator;
    std::string documents;
    std::vector<Type> types;
    std::vector<Component> components;
    std::vector<Configuration> configurations;
    std::vector<TestCase> testCases;
    std::optional<Suite> suite;
    std::vector<Template> templates;
};

namespace detail {

/// A reader of one section, over the string table all sections share.
class Reader {
public:
    Reader(const std::uint8_t *data, std::size_t size, const std::vector<std::string> *strings)
        : data_(data), size_(size), strings_(strings) {}

    const std::uint8_t *take(std::size_t length) {
        if (length > size_) {
            throw ImageError("it ends early");
        }
        const std::uint8_t *taken = data_;
        data_ += length;
        size_ -= length;
        return taken;
    }

    std::uint64_t little(std::size_t bytes) {
        const std::uint8_t *at = take(bytes);
        std::uint64_t value = 0;
        for (std::size_t i = 0; i < bytes; ++i) {
            value |= static_cast<std::uint64_t>(at[i]) << (8 * i);
        }
        return value;
    }

    std::uint8_t u8() {
        return static_cast<std::uint8_t>(little(1));
    }

    std::uint16_t u16() {
        return static_cast<std::uint16_t>(little(2));
    }

    std::uint32_t u32() {
        return static_cast<std::uint32_t>(little(4));
    }

    std::int64_t i64() {
        return static_cast<std::int64_t>(little(8));
    }

    Wide wide() {
        Wide out;
        out.low = little(8);
        out.high = little(8);
        return out;
    }

    bool flag() {
        const std::uint8_t byte = u8();
        if (byte > 1) {
            throw ImageError("a flag that is neither 0 nor 1");
        }
        return byte == 1;
    }

    std::string string() {
        const std::uint32_t number = u32();
        if (number >= strings_->size()) {
            throw ImageError("a string the table does not hold");
        }
        return (*strings_)[number];
    }

    std::vector<std::uint8_t> octets() {
        const std::uint32_t length = u32();
        const std::uint8_t *at = take(length);
        return std::vector<std::uint8_t>(at, at + length);
    }

    template <typename Each> auto list(Each each) {
        using Item = decltype(each(*this));
        const std::uint32_t count = u32();
        std::vector<Item> items;
        // No reservation: a count is the image's word, and an entry takes at
        // least a byte, so the loop ends where the bytes do.
        for (std::uint32_t i = 0; i < count; ++i) {
            items.push_back(each(*this));
        }
        return items;
    }

    template <typename Each> auto option(Each each) -> std::optional<decltype(each(*this))> {
        if (!flag()) {
            return std::nullopt;
        }
        return each(*this);
    }

    std::vector<std::string> strings() {
        return list([](Reader &r) { return r.string(); });
    }

    std::vector<std::uint16_t> words() {
        return list([](Reader &r) { return r.u16(); });
    }

    void end() const {
        if (size_ != 0) {
            throw ImageError("a section holds bytes nothing reads");
        }
    }

    static std::size_t below(std::size_t depth) {
        if (depth >= MAX_DEPTH) {
            throw ImageError("a program nested past the depth a reader follows");
        }
        return depth + 1;
    }

    Class cls() {
        Class out;
        out.kind = u8();
        out.bits = u8();
        const bool integer = out.bits == 8 || out.bits == 16 || out.bits == 32 || out.bits == 64;
        const bool ok = (out.kind == 0 && out.bits == 0) || ((out.kind == 1 || out.kind == 2) && integer) ||
                        (out.kind == 3 && (out.bits == 32 || out.bits == 64)) ||
                        ((out.kind == 4 || out.kind == 5 || out.kind == 6) && out.bits == 0);
        if (!ok) {
            throw ImageError("a class the instruction set does not hold");
        }
        return out;
    }

    std::uint8_t number(std::uint8_t most, const char *what) {
        const std::uint8_t code = u8();
        if (code >= most) {
            throw ImageError(what);
        }
        return code;
    }

    std::vector<Instr> instrs(std::size_t depth) {
        return list([depth](Reader &r) { return r.instr(depth); });
    }

    std::vector<Instr> optionalInstr(std::size_t depth) {
        std::vector<Instr> out;
        if (flag()) {
            out.push_back(instr(depth));
        }
        return out;
    }

    Instr instr(std::size_t depth) {
        depth = below(depth);
        const std::uint8_t tag = u8();
        if (tag > static_cast<std::uint8_t>(Op::Replaced)) {
            throw ImageError("an instruction the set does not hold");
        }
        Instr out;
        out.op = static_cast<Op>(tag);
        const auto operand = [&](std::size_t count) {
            for (std::size_t i = 0; i < count; ++i) {
                out.args.push_back(instr(depth));
            }
        };
        switch (out.op) {
        case Op::Bool:
            out.flag = flag();
            break;
        case Op::Int:
            out.cls = cls();
            out.number = wide();
            break;
        case Op::Real:
            out.cls = cls();
            out.text = string();
            break;
        case Op::Text:
        case Op::Name:
        case Op::Field:
        case Op::Parameter:
            out.text = string();
            break;
        case Op::Bytes:
            out.octets = octets();
            break;
        case Op::Null:
        case Op::Payload:
        case Op::EmptyList:
        case Op::Subject:
            break;
        case Op::Member:
            operand(1);
            out.text = string();
            break;
        case Op::Index:
        case Op::Concat:
        case Op::Otherwise:
            operand(2);
            break;
        case Op::Utf8:
        case Op::Len:
        case Op::Round:
        case Op::Floor:
            operand(1);
            break;
        case Op::Choose:
            operand(3);
            break;
        case Op::Unary:
            out.code = number(4, "an operator the instruction set does not hold");
            out.cls = cls();
            operand(1);
            break;
        case Op::Binary:
            out.code = number(19, "an operator the instruction set does not hold");
            out.cls = cls();
            out.result = cls();
            operand(2);
            break;
        case Op::Total:
        case Op::Checked:
            out.code = u8();
            out.cls = cls();
            out.args = instrs(depth);
            break;
        case Op::Call:
            operand(1);
            for (auto &argument : instrs(depth)) {
                out.args.push_back(std::move(argument));
            }
            break;
        case Op::Record: {
            const std::uint32_t count = u32();
            for (std::uint32_t i = 0; i < count; ++i) {
                out.names.push_back(string());
                out.args.push_back(instr(depth));
            }
            break;
        }
        case Op::Bounded:
            out.count = u32();
            operand(1);
            break;
        case Op::Guarded:
            operand(1);
            out.failed = statements(depth);
            break;
        case Op::List:
            out.args = instrs(depth);
            break;
        case Op::Variant:
            out.text = string();
            out.args = optionalInstr(depth);
            break;
        case Op::Apply:
            out.text = string();
            out.args = instrs(depth);
            break;
        case Op::Replaced:
            out.count = u32();
            out.octets = octets();
            operand(1);
            break;
        }
        return out;
    }

    std::vector<Stmt> statements(std::size_t depth) {
        return list([depth](Reader &r) { return r.statement(depth); });
    }

    Stmt statement(std::size_t depth) {
        depth = below(depth);
        const std::uint8_t tag = u8();
        if (tag > static_cast<std::uint8_t>(StmtOp::BindMessage)) {
            throw ImageError("a statement the set does not hold");
        }
        Stmt out;
        out.op = static_cast<StmtOp>(tag);
        const auto operand = [&](std::size_t count) {
            for (std::size_t i = 0; i < count; ++i) {
                out.args.push_back(instr(depth));
            }
        };
        switch (out.op) {
        case StmtOp::Assign:
            operand(2);
            break;
        case StmtOp::Append:
            out.number = u32();
            operand(2);
            out.body = statements(depth);
            break;
        case StmtOp::Clear:
            operand(1);
            break;
        case StmtOp::Log:
            out.text = string();
            out.args = optionalInstr(depth);
            break;
        case StmtOp::SetVerdict:
            out.verdict = number(4, "a verdict that is none");
            out.args = optionalInstr(depth);
            break;
        case StmtOp::StartTimer:
            out.text = string();
            out.start = static_cast<TimerStart>(number(3, "a timer started in no way"));
            if (out.start == TimerStart::Micros) {
                out.micros = wide();
                if (out.micros.high != 0) {
                    throw ImageError("a duration that is no microsecond count");
                }
            } else if (out.start == TimerStart::Seconds) {
                operand(2);
            }
            break;
        case StmtOp::StopTimer:
        case StmtOp::DynamicError:
            out.text = string();
            break;
        case StmtOp::Raise:
            out.text = string();
            out.detail = string();
            break;
        case StmtOp::Receiving:
            out.body = statements(depth);
            out.otherwise = statements(depth);
            break;
        case StmtOp::ConditionFailed:
            out.number = u32();
            break;
        case StmtOp::BindMessage:
            break;
        }
        return out;
    }

    Block block(std::size_t depth) {
        depth = below(depth);
        return list([depth](Reader &r) {
            Content out;
            const std::uint8_t tag = r.u8();
            switch (tag) {
            case 0:
                out.op = ContentOp::Statement;
                out.statement = r.statement(depth);
                break;
            case 1:
                out.op = ContentOp::If;
                out.arms = r.list([depth](Reader &a) {
                    Arm arm;
                    arm.condition = a.instr(depth);
                    arm.body = a.block(depth);
                    return arm;
                });
                out.body = r.block(depth);
                break;
            case 2:
                out.op = ContentOp::Send;
                out.port = r.string();
                out.message.unit = r.string();
                out.message.event = r.string();
                out.message.args = r.instrs(depth);
                break;
            case 3:
                out.op = ContentOp::Foreach;
                out.item = r.string();
                out.index = r.option([](Reader &i) { return i.string(); });
                out.list.push_back(r.instr(depth));
                out.body = r.block(depth);
                break;
            default:
                throw ImageError("a step of content the set does not hold");
            }
            return out;
        });
    }

    TemplateRef templateRef() {
        TemplateRef out;
        out.alias = string();
        out.unit = string();
        out.event = string();
        out.args = strings();
        out.octets = option([](Reader &r) { return r.u32(); });
        return out;
    }

    Branch branch() {
        Branch out;
        out.kind = static_cast<BranchKind>(number(3, "a branch of no kind"));
        out.name = string();
        if (out.kind == BranchKind::Receive) {
            out.templateRef = option([](Reader &r) { return r.templateRef(); });
        }
        return out;
    }

    Program program() {
        Program out;
        out.variables = list([](Reader &r) {
            Variable v;
            v.id = r.string();
            switch (r.number(2, "a variable that starts in no way known")) {
            case 0:
                v.start.push_back(r.instr(0));
                break;
            default:
                v.parameter = r.u32();
                break;
            }
            return v;
        });
        out.states = list([](Reader &r) {
            StateProgram s;
            s.entry = r.list([](Reader &b) { return b.block(0); });
            s.exit = r.list([](Reader &b) { return b.block(0); });
            return s;
        });
        out.transitions = list([](Reader &r) {
            TransitionProgram t;
            t.condition = r.optionalInstr(0);
            t.matched = r.option([](Reader &m) { return m.instrs(0); });
            t.branch = r.option([](Reader &b) { return b.branch(); });
            t.take = r.statements(0);
            t.content = r.block(0);
            return t;
        });
        return out;
    }

    Matcher matcher(std::size_t depth) {
        depth = below(depth);
        const std::uint8_t tag = u8();
        if (tag > static_cast<std::uint8_t>(MatcherOp::Not)) {
            throw ImageError("a matcher the set does not hold");
        }
        Matcher out;
        out.op = static_cast<MatcherOp>(tag);
        const auto part = [&] { out.parts.push_back(matcher(depth)); };
        switch (out.op) {
        case MatcherOp::True:
            break;
        case MatcherOp::Compare:
            out.comparison = number(3, "a comparison that is none");
            out.operands.push_back(instr(depth));
            out.operands.push_back(instr(depth));
            break;
        case MatcherOp::Count:
            out.comparison = number(3, "a comparison that is none");
            out.count = u32();
            out.characters = flag();
            out.operands.push_back(instr(depth));
            break;
        case MatcherOp::Template:
            out.name = string();
            out.operands.push_back(instr(depth));
            for (auto &argument : instrs(depth)) {
                out.operands.push_back(std::move(argument));
            }
            break;
        case MatcherOp::Absent:
            out.operands.push_back(instr(depth));
            break;
        case MatcherOp::Present:
        case MatcherOp::AbsentOr:
            out.operands.push_back(instr(depth));
            part();
            break;
        case MatcherOp::Case:
            out.operands.push_back(instr(depth));
            out.name = string();
            if (flag()) {
                part();
            }
            break;
        case MatcherOp::All:
        case MatcherOp::Any:
            out.parts = list([depth](Reader &r) { return r.matcher(depth); });
            break;
        case MatcherOp::Not:
            part();
            break;
        }
        return out;
    }

    Template templateTable() {
        Template out;
        out.name = string();
        out.type = u32();
        out.parameters = list([](Reader &r) {
            std::string name = r.string();
            const std::uint32_t type = r.u32();
            return std::make_pair(std::move(name), type);
        });
        out.matcher = matcher(0);
        out.value = optionalInstr(0);
        return out;
    }

    IntType intType() {
        IntType out;
        out.bits = u8();
        if (out.bits != 8 && out.bits != 16 && out.bits != 32 && out.bits != 64) {
            throw ImageError("an integer of no width");
        }
        out.isSigned = flag();
        return out;
    }

    Type type() {
        Type out;
        out.kind = static_cast<TypeKind>(number(10, "a type of no known kind"));
        switch (out.kind) {
        case TypeKind::Bool:
            break;
        case TypeKind::Int:
            out.integer = intType();
            break;
        case TypeKind::Float:
            out.bits = u8();
            if (out.bits != 32 && out.bits != 64) {
                throw ImageError("a float of no width");
            }
            break;
        case TypeKind::Text:
        case TypeKind::Bytes:
            out.max = u32();
            break;
        case TypeKind::Enum:
            out.name = string();
            out.integer = intType();
            out.strict = flag();
            out.variants = list([](Reader &r) {
                Variant v;
                v.name = r.string();
                v.value = r.wide();
                return v;
            });
            break;
        case TypeKind::Record:
            out.name = string();
            out.fields = list([](Reader &r) {
                std::string name = r.string();
                const std::uint32_t type = r.u32();
                return std::make_pair(std::move(name), type);
            });
            break;
        case TypeKind::Union:
            out.name = string();
            out.tag = string();
            out.tagEnum = u32();
            out.cases = list([](Reader &r) {
                UnionCase c;
                c.variant = r.string();
                c.value = r.wide();
                c.record = r.option([](Reader &n) { return n.u32(); });
                return c;
            });
            break;
        case TypeKind::Optional:
            out.element = u32();
            break;
        case TypeKind::List:
            out.element = u32();
            out.max = u32();
            break;
        }
        return out;
    }

    Value value() {
        Value out;
        out.kind = static_cast<ValueKind>(number(5, "a value of no known kind"));
        switch (out.kind) {
        case ValueKind::Bool:
            out.flag = flag();
            break;
        case ValueKind::Integer:
            out.number = wide();
            break;
        case ValueKind::Text:
        case ValueKind::Variant:
            out.text = string();
            break;
        case ValueKind::Bytes:
            out.octets = octets();
            break;
        }
        return out;
    }

    Component component() {
        Component out;
        out.name = string();
        out.events = strings();
        out.states = list([](Reader &r) {
            State s;
            s.name = r.string();
            s.parent = r.u16();
            s.lastDescendant = r.u16();
            s.kindInitial = r.u16();
            return s;
        });
        out.histories = list([](Reader &r) {
            History h;
            h.name = r.string();
            h.deepParent = r.u16();
            h.defaultTransition = r.u16();
            return h;
        });
        out.transitions = list([](Reader &r) {
            Transition t;
            t.flagsSource = r.u16();
            t.targets = r.u16();
            return t;
        });
        out.pool = words();
        out.initial = u16();
        out.bounds.configuration = u32();
        out.bounds.enabled = u32();
        out.bounds.historyDefaults = u32();
        out.bounds.depth = u32();
        out.bounds.entryWalk = u32();
        out.ceiling = u32();
        out.invocations = list([](Reader &r) {
            Invocation invocation;
            invocation.state = r.u16();
            invocation.ptc = r.string();
            return invocation;
        });
        out.firstWritten = words();
        out.triggers = words();
        out.triggerEvents = words();
        out.program = program();
        return out;
    }

    Endpoint endpoint() {
        Endpoint out;
        out.component = string();
        out.port = string();
        return out;
    }

    std::vector<PortMessage> messages() {
        return list([](Reader &r) {
            PortMessage m;
            m.name = r.string();
            m.event = r.string();
            m.record = r.u32();
            return m;
        });
    }

    std::vector<std::pair<std::string, std::uint32_t>> namedNumbers() {
        return list([](Reader &r) {
            std::string name = r.string();
            const std::uint32_t number = r.u32();
            return std::make_pair(std::move(name), number);
        });
    }

    Configuration configuration() {
        Configuration out;
        out.name = string();
        out.mtc = u32();
        out.ptcs = namedNumbers();
        out.componentTypes = list([](Reader &r) {
            ComponentType t;
            t.component = r.u32();
            t.ports = r.strings();
            t.capacities = r.namedNumbers();
            t.timers = r.strings();
            return t;
        });
        out.connections = list([](Reader &r) {
            Endpoint a = r.endpoint();
            Endpoint b = r.endpoint();
            return std::make_pair(std::move(a), std::move(b));
        });
        out.mappings = list([](Reader &r) {
            Endpoint port = r.endpoint();
            std::string system = r.string();
            return std::make_pair(std::move(port), std::move(system));
        });
        out.moduleParameters = strings();
        out.systemPorts = list([](Reader &r) {
            SystemPort p;
            p.id = r.string();
            p.inputs = r.messages();
            p.outputs = r.messages();
            p.octetsIn = r.option([](Reader &n) { return n.u32(); });
            p.octetsOut = r.option([](Reader &n) { return n.u32(); });
            p.parameters = r.list([](Reader &m) {
                MapParameter parameter;
                parameter.name = m.string();
                parameter.type = m.u32();
                switch (m.u8()) {
                case 0:
                    parameter.moduleParameter = m.string();
                    break;
                case 1:
                    parameter.value = m.value();
                    break;
                default:
                    throw ImageError("a map parameter of no known kind");
                }
                return parameter;
            });
            return p;
        });
        return out;
    }

    TestCase testCase() {
        TestCase out;
        out.name = string();
        out.description = option([](Reader &r) { return r.string(); });
        out.configuration = u32();
        return out;
    }

    Selection selection(std::size_t depth) {
        if (depth > MAX_SELECTION_DEPTH) {
            throw ImageError("a selection too deep");
        }
        Selection out;
        out.kind = number(3, "a selection of no known kind");
        if (out.kind == 0) {
            out.feature = u32();
        } else {
            out.parts = list([depth](Reader &r) { return r.selection(depth + 1); });
        }
        return out;
    }

    Suite suite() {
        Suite out;
        out.name = string();
        out.version = option([](Reader &r) { return r.string(); });
        out.parameters = list([](Reader &r) {
            ModuleParameter p;
            p.id = r.string();
            p.type = r.u32();
            p.defaultValue = r.option([](Reader &v) { return v.value(); });
            p.description = r.option([](Reader &t) { return t.string(); });
            p.secret = r.flag();
            return p;
        });
        out.features = list([](Reader &r) {
            Feature f;
            f.name = r.string();
            f.requiredFeatures = r.strings();
            return f;
        });
        out.executes = list([](Reader &r) {
            Execute e;
            e.testCase = r.u32();
            e.guard = r.option([](Reader &n) { return n.i64(); });
            e.maxRounds = r.option([](Reader &n) { return n.u32(); });
            e.selection = r.option([](Reader &s) { return s.selection(0); });
            return e;
        });
        return out;
    }

private:
    const std::uint8_t *data_;
    std::size_t size_;
    const std::vector<std::string> *strings_;
};

inline void require(bool holds, const char *what) {
    if (!holds) {
        throw ImageError(what);
    }
}

inline bool selects(const Selection &selection, std::size_t features) {
    if (selection.kind == 0) {
        return selection.feature < features;
    }
    for (const Selection &part : selection.parts) {
        if (!selects(part, features)) {
            return false;
        }
    }
    return true;
}

inline void namedTemplates(const Matcher &matcher, std::vector<std::string> &into) {
    if (matcher.op == MatcherOp::Template) {
        into.push_back(matcher.name);
    }
    for (const Matcher &part : matcher.parts) {
        namedTemplates(part, into);
    }
}

/// The checks of one component's rows: every number names what is there.
inline void checkComponent(const Component &component) {
    constexpr std::uint16_t TOP = 0x8000;
    constexpr std::uint16_t SECOND = 0x4000;
    constexpr std::uint16_t ABSENT = 0x3FFF;
    constexpr std::uint16_t TARGET_NONE = 0x7FFF;
    const std::size_t states = component.states.size();
    const std::size_t histories = component.histories.size();
    const std::size_t transitions = component.transitions.size();
    const auto state = [&](std::uint16_t id) { return id < states; };
    const auto stateOrAbsent = [&](std::uint16_t id) { return id == ABSENT || state(id); };
    const auto transition = [&](std::uint16_t id) { return id < transitions; };
    const auto target = [&](std::uint16_t word) {
        return (word & TOP) != 0 ? static_cast<std::size_t>(word & ~TOP) < histories : state(word);
    };
    const auto listOf = [&](const std::vector<std::uint16_t> &list, std::size_t at, const auto &holds) {
        if (at >= list.size()) {
            return false;
        }
        const std::size_t count = list[at];
        if (count > list.size() - at - 1) {
            return false;
        }
        for (std::size_t i = 0; i < count; ++i) {
            if (!holds(list[at + 1 + i])) {
                return false;
            }
        }
        return true;
    };

    require(component.program.states.size() == states, "a program that is not one for each state");
    require(component.program.transitions.size() == transitions, "a program that is not one for each transition");
    for (const State &row : component.states) {
        const std::uint16_t initial = row.kindInitial & static_cast<std::uint16_t>(~(TOP | SECOND));
        require(stateOrAbsent(row.parent) && state(row.lastDescendant) && (initial == ABSENT || transition(initial)),
                "a state row that names what is not there");
    }
    for (const History &row : component.histories) {
        require(state(row.deepParent & static_cast<std::uint16_t>(~TOP)) && transition(row.defaultTransition),
                "a history row that names what is not there");
    }
    for (const Transition &row : component.transitions) {
        const std::uint16_t source = row.flagsSource & static_cast<std::uint16_t>(~(TOP | SECOND));
        bool targets = false;
        if (row.targets == TARGET_NONE) {
            targets = true;
        } else if ((row.targets & SECOND) != 0 && (row.targets & TOP) == 0) {
            targets = listOf(component.pool, row.targets & static_cast<std::uint16_t>(~SECOND), target);
        } else {
            targets = target(row.targets);
        }
        require(stateOrAbsent(source) && targets, "a transition row that names what is not there");
    }
    require(transition(component.initial), "an initial transition that is not there");
    for (const Invocation &invocation : component.invocations) {
        require(state(invocation.state), "an invocation in a state that is not there");
    }

    const std::size_t events = component.events.size();
    require(component.firstWritten.size() == states + 1, "first written transitions for other states");
    require(component.triggers.size() == transitions, "triggers for other transitions");
    for (const std::uint16_t first : component.firstWritten) {
        require(first <= transitions, "a first written transition that is not there");
    }
    for (const std::uint16_t position : component.triggers) {
        require(position == ABSENT || listOf(component.triggerEvents, position,
                                             [&](std::uint16_t event) { return event >= 1 && event <= events; }),
                "a trigger that names what is not there");
    }
}

inline void check(const SuiteImage &image) {
    const auto typed = [&](std::uint32_t number) { return number < image.types.size(); };
    const auto record = [&](std::uint32_t number) {
        return typed(number) && image.types[number].kind == TypeKind::Record;
    };
    for (std::size_t own = 0; own < image.types.size(); ++own) {
        const Type &type = image.types[own];
        const auto before = [&](std::uint32_t number) { return number < own; };
        bool ok = true;
        switch (type.kind) {
        case TypeKind::Bool:
        case TypeKind::Int:
        case TypeKind::Float:
        case TypeKind::Text:
        case TypeKind::Bytes:
        case TypeKind::Enum:
            break;
        case TypeKind::Record:
            for (const auto &field : type.fields) {
                ok = ok && before(field.second);
            }
            break;
        case TypeKind::Union:
            ok = before(type.tagEnum);
            for (const UnionCase &c : type.cases) {
                ok = ok && (!c.record || before(*c.record));
            }
            break;
        case TypeKind::Optional:
        case TypeKind::List:
            ok = before(type.element);
            break;
        }
        require(ok, "a type that names what is not there");
    }
    for (const Component &component : image.components) {
        checkComponent(component);
    }
    for (const Configuration &configuration : image.configurations) {
        const auto componentType = [&](std::uint32_t number) { return number < configuration.componentTypes.size(); };
        bool ok = componentType(configuration.mtc);
        for (const auto &ptc : configuration.ptcs) {
            ok = ok && componentType(ptc.second);
        }
        for (const ComponentType &type : configuration.componentTypes) {
            ok = ok && type.component < image.components.size();
        }
        require(ok, "a configuration that names a component that is not there");
        for (const SystemPort &port : configuration.systemPorts) {
            bool carried = true;
            for (const auto *messages : {&port.inputs, &port.outputs}) {
                for (const PortMessage &message : *messages) {
                    carried = carried && record(message.record);
                }
            }
            for (const MapParameter &parameter : port.parameters) {
                carried = carried && typed(parameter.type);
            }
            require(carried, "a system port that names a type that is not there");
        }
    }
    for (const TestCase &testCase : image.testCases) {
        require(testCase.configuration < image.configurations.size(),
                "a test case that names a configuration that is not there");
    }
    if (image.suite) {
        for (const ModuleParameter &parameter : image.suite->parameters) {
            require(typed(parameter.type), "a module parameter of a type that is not there");
        }
        for (const Execute &execute : image.suite->executes) {
            require(execute.testCase < image.testCases.size() &&
                        (!execute.selection || selects(*execute.selection, image.suite->features.size())),
                    "an execution that names what is not there");
        }
    }
    std::set<std::string> names;
    for (const Template &each : image.templates) {
        require(names.insert(each.name).second, "two templates of one name");
    }
    for (const Template &each : image.templates) {
        std::vector<std::string> named;
        namedTemplates(each.matcher, named);
        bool ok = typed(each.type);
        for (const auto &parameter : each.parameters) {
            ok = ok && typed(parameter.second);
        }
        for (const std::string &name : named) {
            ok = ok && names.count(name) != 0;
        }
        require(ok, "a template that names what is not there");
    }
}

}  // namespace detail

/// The image @p bytes hold. Throws ImageError where they are not a whole image
/// of the version this runtime reads, or where a number names what is not
/// there.
inline SuiteImage read(const std::uint8_t *data, std::size_t size) {
    constexpr std::size_t SECTIONS = 8;
    constexpr std::size_t HEADER = sizeof(MAGIC) + 2 + 2 + 4 + SECTIONS * 12;
    detail::Reader header(data, size, nullptr);
    const std::uint8_t *magic = header.take(sizeof(MAGIC));
    for (std::size_t i = 0; i < sizeof(MAGIC); ++i) {
        detail::require(magic[i] == static_cast<std::uint8_t>(MAGIC[i]), "the magic number");
    }
    detail::require(header.u16() == VERSION, "a version this runtime does not read");
    detail::require(header.u16() == 0, "unknown flags");
    detail::require(header.u32() == SECTIONS, "the number of sections");
    const std::uint8_t *bodies[SECTIONS] = {};
    std::size_t lengths[SECTIONS] = {};
    std::size_t expected = HEADER;
    for (std::size_t i = 0; i < SECTIONS; ++i) {
        detail::require(header.u32() == i + 1, "the order of the sections");
        const std::size_t offset = header.u32();
        const std::size_t length = header.u32();
        detail::require(offset == expected, "a section is not where the one before ends");
        detail::require(offset <= size && length <= size - offset, "a section runs past the end");
        bodies[i] = data + offset;
        lengths[i] = length;
        expected = offset + length;
    }
    detail::require(expected == size, "bytes after the last section");

    detail::Reader table(bodies[0], lengths[0], nullptr);
    const std::vector<std::string> strings = table.list([](detail::Reader &r) {
        const std::vector<std::uint8_t> octets = r.octets();
        return std::string(octets.begin(), octets.end());
    });
    table.end();

    const auto section = [&](std::size_t number) { return detail::Reader(bodies[number], lengths[number], &strings); };
    SuiteImage image;
    detail::Reader provenance = section(1);
    image.generator = provenance.string();
    image.documents = provenance.string();
    provenance.end();
    detail::Reader types = section(2);
    image.types = types.list([](detail::Reader &r) { return r.type(); });
    types.end();
    detail::Reader components = section(3);
    image.components = components.list([](detail::Reader &r) { return r.component(); });
    components.end();
    detail::Reader configurations = section(4);
    image.configurations = configurations.list([](detail::Reader &r) { return r.configuration(); });
    configurations.end();
    detail::Reader testCases = section(5);
    image.testCases = testCases.list([](detail::Reader &r) { return r.testCase(); });
    testCases.end();
    detail::Reader suite = section(6);
    image.suite = suite.option([](detail::Reader &r) { return r.suite(); });
    suite.end();
    detail::Reader templates = section(7);
    image.templates = templates.list([](detail::Reader &r) { return r.templateTable(); });
    templates.end();
    detail::check(image);
    return image;
}

inline SuiteImage read(const std::vector<std::uint8_t> &bytes) {
    return read(bytes.data(), bytes.size());
}

}  // namespace SCE::Test::Image

#endif  // SCE_CPP_TEST_IMAGE_H
