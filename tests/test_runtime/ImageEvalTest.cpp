// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The evaluator of a suite image (docs/adr/0242, D4): each instruction and
// each matcher of docs/SCE_SUITE_IMAGE.md, over an image written here by hand.

#include <gtest/gtest.h>

#include <cstdint>
#include <string>
#include <utility>
#include <vector>

#include "test/ImageEval.h"

namespace {

namespace Image = SCE::Test::Image;
using Image::Datum;
using Image::Instr;
using Image::Matcher;
using Image::MatcherOp;
using Image::Op;

constexpr Image::Class BOOL{0, 0};
constexpr Image::Class U8{1, 8};
constexpr Image::Class I8{2, 8};
constexpr Image::Class I32{2, 32};
constexpr Image::Class F64{3, 64};
constexpr Image::Class VALUE{6, 0};

// The numbers of the operators (docs/SCE_SUITE_IMAGE.md).
enum Binary : std::uint8_t {
    ADD,
    SUB,
    MUL,
    DIV,
    REM,
    EQ,
    NE,
    LT,
    GT,
    LE,
    GE,
    AND,
    OR,
    BITAND,
    BITOR,
    XOR,
    SHL,
    SHR,
    USHR
};

Instr node(Op op, std::vector<Instr> args = {}) {
    Instr out;
    out.op = op;
    out.args = std::move(args);
    return out;
}

Instr integer(std::int64_t value, Image::Class cls = I32) {
    Instr out = node(Op::Int);
    out.cls = cls;
    out.number.low = static_cast<std::uint64_t>(value);
    return out;
}

Instr boolean(bool value) {
    Instr out = node(Op::Bool);
    out.flag = value;
    return out;
}

Instr text(const std::string &value) {
    Instr out = node(Op::Text);
    out.text = value;
    return out;
}

Instr named(Op op, const std::string &value, std::vector<Instr> args = {}) {
    Instr out = node(op, std::move(args));
    out.text = value;
    return out;
}

Instr binary(Binary code, Image::Class operand, Image::Class result, Instr left, Instr right) {
    Instr out = node(Op::Binary, {std::move(left), std::move(right)});
    out.code = code;
    out.cls = operand;
    out.result = result;
    return out;
}

Instr operation(Op op, std::uint8_t code, Image::Class cls, std::vector<Instr> args) {
    Instr out = node(op, std::move(args));
    out.code = code;
    out.cls = cls;
    return out;
}

struct Host : Image::EvalHost {
    std::vector<std::size_t> failures;

    bool in(const std::string &state) override {
        return state == "busy";
    }

    std::string freshSendId() override {
        return "id1";
    }

    void failed(const std::vector<Image::Stmt> &statements) override {
        failures.push_back(statements.size());
    }
};

class SuiteImageEvalTest : public ::testing::Test {
protected:
    Image::SuiteImage image;
    Image::Scope scope;
    Host host;

    Datum eval(const Instr &instr) {
        Image::Evaluator evaluator(image, scope, host);
        return evaluator.eval(instr);
    }

    std::int64_t number(const Instr &instr) {
        return static_cast<std::int64_t>(eval(instr).number);
    }

    bool truth(const Instr &instr) {
        return eval(instr).flag;
    }

    bool matches(const Matcher &matcher) {
        Image::Evaluator evaluator(image, scope, host);
        return evaluator.matches(matcher);
    }
};

TEST_F(SuiteImageEvalTest, Constants) {
    EXPECT_TRUE(truth(boolean(true)));
    EXPECT_EQ(number(integer(-1, I8)), -1);
    EXPECT_EQ(number(integer(-1, U8)), 255);
    Instr real = node(Op::Real);
    real.cls = F64;
    real.text = "2.5";
    EXPECT_EQ(eval(real).real, 2.5);
    EXPECT_EQ(eval(text("a")).text, "a");
    Instr bytes = node(Op::Bytes);
    bytes.octets = {1, 2};
    EXPECT_EQ(eval(bytes).octets, (std::vector<std::uint8_t>{1, 2}));
    EXPECT_TRUE(eval(node(Op::Null)).isNull());
    EXPECT_TRUE(eval(node(Op::EmptyList)).items.empty());
}

TEST_F(SuiteImageEvalTest, ReadsWhatTheScopeHolds) {
    scope.variables["v"] = Datum::integer(3, false);
    scope.locals.emplace_back("l", Datum::integer(4, false));
    scope.payload = Datum::string("p");
    scope.subject = Datum::string("s");
    EXPECT_EQ(number(named(Op::Field, "v")), 3);
    EXPECT_EQ(number(named(Op::Name, "v")), 3);
    EXPECT_EQ(number(named(Op::Name, "l")), 4);
    EXPECT_EQ(number(named(Op::Parameter, "l")), 4);
    EXPECT_EQ(eval(node(Op::Payload)).text, "p");
    EXPECT_EQ(eval(node(Op::Subject)).text, "s");
    EXPECT_THROW(eval(named(Op::Field, "missing")), Image::EvalFailure);
}

TEST_F(SuiteImageEvalTest, RecordsListsAndUnions) {
    Instr record = node(Op::Record, {integer(1), text("x")});
    record.names = {"a", "b"};
    EXPECT_EQ(eval(named(Op::Member, "b", {record})).text, "x");
    EXPECT_THROW(eval(named(Op::Member, "c", {record})), Image::EvalFailure);
    const Instr list = node(Op::List, {integer(5), integer(6)});
    EXPECT_EQ(number(node(Op::Index, {list, integer(1)})), 6);
    EXPECT_THROW(eval(node(Op::Index, {list, integer(2)})), Image::EvalFailure);
    EXPECT_THROW(eval(node(Op::Index, {list, integer(-1)})), Image::EvalFailure);
    EXPECT_EQ(number(node(Op::Len, {list})), 2);
    const Instr variant = named(Op::Variant, "some", {record});
    EXPECT_EQ(eval(variant).text, "some");
    EXPECT_EQ(eval(named(Op::Member, "value", {variant})).items.size(), 2u);
    EXPECT_EQ(eval(node(Op::Utf8, {text("ab")})).octets.size(), 2u);
}

TEST_F(SuiteImageEvalTest, UnaryAndBinaryOperators) {
    EXPECT_EQ(number(operation(Op::Unary, 0, I32, {integer(3)})), -3);
    EXPECT_EQ(number(operation(Op::Unary, 1, I32, {integer(3)})), 3);
    EXPECT_FALSE(truth(operation(Op::Unary, 2, BOOL, {boolean(true)})));
    EXPECT_EQ(number(operation(Op::Unary, 3, U8, {integer(0, U8)})), 255);
    EXPECT_EQ(number(binary(ADD, I8, I8, integer(127, I8), integer(1, I8))), -128);
    EXPECT_EQ(number(binary(SUB, U8, U8, integer(0, U8), integer(1, U8))), 255);
    EXPECT_EQ(number(binary(MUL, I32, I32, integer(6), integer(7))), 42);
    EXPECT_EQ(number(binary(DIV, I32, I32, integer(-7), integer(2))), -3);
    EXPECT_EQ(number(binary(REM, I32, I32, integer(-7), integer(2))), -1);
    EXPECT_THROW(eval(binary(DIV, I32, I32, integer(1), integer(0))), Image::EvalFailure);
    EXPECT_TRUE(truth(binary(EQ, I32, BOOL, integer(1), integer(1))));
    EXPECT_TRUE(truth(binary(NE, I32, BOOL, integer(1), integer(2))));
    EXPECT_TRUE(truth(binary(LT, I8, BOOL, integer(-1, I8), integer(1, I8))));
    EXPECT_FALSE(truth(binary(LT, U8, BOOL, integer(-1, I8), integer(1, I8))));
    EXPECT_TRUE(truth(binary(GT, I32, BOOL, integer(2), integer(1))));
    EXPECT_TRUE(truth(binary(LE, I32, BOOL, integer(1), integer(1))));
    EXPECT_TRUE(truth(binary(GE, I32, BOOL, integer(1), integer(1))));
    // The second operand of `and` and `or` is evaluated only where it decides.
    const Instr failing = named(Op::Field, "missing");
    EXPECT_FALSE(truth(binary(AND, BOOL, BOOL, boolean(false), failing)));
    EXPECT_TRUE(truth(binary(OR, BOOL, BOOL, boolean(true), failing)));
    EXPECT_EQ(number(binary(BITAND, I32, I32, integer(6), integer(3))), 2);
    EXPECT_EQ(number(binary(BITOR, I32, I32, integer(6), integer(3))), 7);
    EXPECT_EQ(number(binary(XOR, I32, I32, integer(6), integer(3))), 5);
    EXPECT_EQ(number(binary(SHL, U8, U8, integer(1, U8), integer(8, U8))), 0);
    EXPECT_EQ(number(binary(SHR, I8, I8, integer(-4, I8), integer(1, I8))), -2);
    EXPECT_EQ(number(binary(SHR, I8, I8, integer(-4, I8), integer(9, I8))), -1);
    EXPECT_EQ(number(binary(USHR, I8, I8, integer(-1, I8), integer(4, I8))), 15);
}

TEST_F(SuiteImageEvalTest, TotalAndCheckedOperations) {
    EXPECT_EQ(number(operation(Op::Total, 0, U8, {integer(200, U8), integer(100, U8)})), 44);
    EXPECT_EQ(number(operation(Op::Total, 4, U8, {integer(200, U8), integer(100, U8)})), 255);
    EXPECT_EQ(number(operation(Op::Total, 5, U8, {integer(1, U8), integer(2, U8)})), 0);
    EXPECT_EQ(number(operation(Op::Total, 3, I8, {integer(-128, I8)})), -128);
    EXPECT_EQ(number(operation(Op::Total, 7, I8, {integer(-128, I8)})), 127);
    EXPECT_EQ(number(operation(Op::Total, 8, I32, {integer(2), integer(3)})), 3);
    EXPECT_EQ(number(operation(Op::Total, 9, I32, {integer(2), integer(3)})), 2);
    EXPECT_EQ(number(operation(Op::Checked, 0, I32, {integer(1), integer(2)})), 3);
    EXPECT_THROW(eval(operation(Op::Checked, 0, I8, {integer(127, I8), integer(1, I8)})), Image::EvalFailure);
    EXPECT_THROW(eval(operation(Op::Checked, 1, U8, {integer(0, U8), integer(1, U8)})), Image::EvalFailure);
    EXPECT_THROW(eval(operation(Op::Checked, 3, I32, {integer(1), integer(0)})), Image::EvalFailure);
    EXPECT_THROW(eval(operation(Op::Checked, 5, I8, {integer(-128, I8)})), Image::EvalFailure);
    EXPECT_THROW(eval(operation(Op::Checked, 6, U8, {integer(-1)})), Image::EvalFailure);
    EXPECT_EQ(number(operation(Op::Checked, 6, U8, {integer(200)})), 200);
    EXPECT_EQ(number(operation(Op::Checked, 7, I32, {node(Op::List, {integer(9)}), integer(0)})), 9);
    EXPECT_EQ(number(operation(Op::Checked, 8, I32, {integer(1), integer(4)})), 16);
    EXPECT_THROW(eval(operation(Op::Checked, 9, I32, {integer(1), integer(-1)})), Image::EvalFailure);
    EXPECT_EQ(number(operation(Op::Checked, 10, I8, {integer(-1, I8), integer(4, I8)})), 15);
}

TEST_F(SuiteImageEvalTest, ChoiceBoundsAndReals) {
    EXPECT_EQ(number(node(Op::Choose, {boolean(true), integer(1), named(Op::Field, "missing")})), 1);
    EXPECT_EQ(number(node(Op::Otherwise, {node(Op::Null), integer(2)})), 2);
    EXPECT_EQ(number(node(Op::Otherwise, {integer(1), named(Op::Field, "missing")})), 1);
    EXPECT_EQ(eval(node(Op::Concat, {text("n="), integer(-2)})).text, "n=-2");
    Instr real = node(Op::Real);
    real.cls = F64;
    real.text = "2.5";
    EXPECT_EQ(number(node(Op::Round, {real})), 3);
    EXPECT_EQ(number(node(Op::Floor, {real})), 2);
    Instr bounded = node(Op::Bounded, {text("abc")});
    bounded.count = 2;
    EXPECT_THROW(eval(bounded), Image::EvalFailure);
    bounded.count = 3;
    EXPECT_EQ(eval(bounded).text, "abc");
    Instr bytes = node(Op::Bytes);
    bytes.octets = {1, 2, 3};
    Instr replaced = node(Op::Replaced, {bytes});
    replaced.count = 1;
    replaced.octets = {9};
    EXPECT_EQ(eval(replaced).octets, (std::vector<std::uint8_t>{1, 9, 3}));
    replaced.count = 3;
    EXPECT_THROW(eval(replaced), Image::EvalFailure);
    Instr guarded = node(Op::Guarded, {named(Op::Field, "missing")});
    guarded.failed.resize(2);
    EXPECT_FALSE(truth(guarded));
    EXPECT_EQ(host.failures, (std::vector<std::size_t>{2}));
}

TEST_F(SuiteImageEvalTest, Calls) {
    EXPECT_EQ(eval(node(Op::Call, {named(Op::Name, "sceFreshSendId")})).text, "id1");
    EXPECT_TRUE(truth(node(Op::Call, {named(Op::Name, "sceIn"), text("busy")})));
    EXPECT_EQ(number(node(Op::Call, {named(Op::Name, "sceToNumber_E"), integer(2)})), 2);
    EXPECT_THROW(eval(node(Op::Call, {named(Op::Name, "unknown")})), Image::EvalFailure);
}

/// The template `atLeast(low)`: matches a value of at least `low`, and sends
/// `low`.
Image::Template atLeast() {
    Image::Template out;
    out.name = "atLeast";
    out.parameters = {{"low", 0}};
    out.matcher.op = MatcherOp::Compare;
    out.matcher.comparison = 1;
    out.matcher.operands = {node(Op::Subject), named(Op::Parameter, "low")};
    out.value = {named(Op::Parameter, "low")};
    return out;
}

Matcher matcher(MatcherOp op, std::vector<Instr> operands = {}, std::vector<Matcher> parts = {}) {
    Matcher out;
    out.op = op;
    out.operands = std::move(operands);
    out.parts = std::move(parts);
    return out;
}

TEST_F(SuiteImageEvalTest, EachMatcher) {
    image.templates = {atLeast()};
    scope.subject = Datum::integer(5, true);
    const Instr subject = node(Op::Subject);
    const Matcher yes = matcher(MatcherOp::True);
    const Matcher no = matcher(MatcherOp::Not, {}, {yes});
    EXPECT_TRUE(matches(yes));
    EXPECT_FALSE(matches(no));

    Matcher equal = matcher(MatcherOp::Compare, {subject, integer(5)});
    EXPECT_TRUE(matches(equal));
    equal.comparison = 2;
    EXPECT_TRUE(matches(equal));
    equal.operands[1] = integer(4);
    EXPECT_FALSE(matches(equal));

    Matcher count = matcher(MatcherOp::Count, {text("\xC3\xA9")});
    count.count = 2;
    EXPECT_TRUE(matches(count));
    count.characters = true;
    EXPECT_FALSE(matches(count));
    count.comparison = 2;
    EXPECT_TRUE(matches(count));

    Matcher other = matcher(MatcherOp::Template, {subject, integer(3)});
    other.name = "atLeast";
    EXPECT_TRUE(matches(other));
    other.operands[1] = integer(6);
    EXPECT_FALSE(matches(other));

    EXPECT_TRUE(matches(matcher(MatcherOp::Absent, {node(Op::Null)})));
    EXPECT_FALSE(matches(matcher(MatcherOp::Present, {node(Op::Null)}, {yes})));
    EXPECT_TRUE(matches(matcher(MatcherOp::Present, {subject}, {yes})));
    EXPECT_TRUE(matches(matcher(MatcherOp::AbsentOr, {node(Op::Null)}, {no})));
    EXPECT_FALSE(matches(matcher(MatcherOp::AbsentOr, {subject}, {no})));

    const Instr record = [] {
        Instr out = node(Op::Record, {integer(1)});
        out.names = {"a"};
        return out;
    }();
    Matcher variant = matcher(MatcherOp::Case, {named(Op::Variant, "some", {record})});
    variant.name = "some";
    EXPECT_TRUE(matches(variant));
    variant.parts = {no};
    EXPECT_FALSE(matches(variant));
    variant.name = "none";
    EXPECT_FALSE(matches(variant));

    EXPECT_TRUE(matches(matcher(MatcherOp::All, {}, {yes, yes})));
    EXPECT_FALSE(matches(matcher(MatcherOp::All, {}, {yes, no})));
    EXPECT_TRUE(matches(matcher(MatcherOp::Any, {}, {no, yes})));
    EXPECT_FALSE(matches(matcher(MatcherOp::Any, {}, {no, no})));
}

TEST_F(SuiteImageEvalTest, ATemplateIsAppliedToTheValueItMatchesOrSends) {
    image.templates = {atLeast()};
    EXPECT_EQ(number(named(Op::Apply, "atLeast", {integer(7)})), 7);
    EXPECT_TRUE(truth(named(Op::Apply, "atLeast", {integer(8), integer(7)})));
    EXPECT_FALSE(truth(named(Op::Apply, "atLeast", {integer(6), integer(7)})));
    EXPECT_TRUE(scope.locals.empty());
    EXPECT_THROW(eval(named(Op::Apply, "none")), Image::EvalFailure);
}

}  // namespace
