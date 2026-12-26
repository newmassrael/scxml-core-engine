#define CASES_TWICE(x) ((x) + (x))         // finds
#define CASES_EACH(f, ...) f(__VA_ARGS__)  // finds
#define CASES_SWITCH 1

namespace cases {

#if CASES_SWITCH
constexpr bool SWITCHED = true;
#endif

}  // namespace cases
