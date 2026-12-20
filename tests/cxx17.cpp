// mitsuami.hpp in C++17, where structs are filled by chained setters: built
// and run by tests/build-systems.sh on a Broadway display: it makes a window
// and exits on a timer. It exercises what the counter
// doesn't: events with their data, timers, flags, the other create calls, the
// instance's calls as the App's methods, the registry's helpers, and an app
// refusing a toolkit.
#include <string>

// Xlib first, as an app on MIMI_ROP_xlib_surface may have it: its macros
// (Success, None, Bool, Status) mustn't meet the header's names.
#if defined(__has_include)
#if __has_include(<X11/Xlib.h>)
#include <X11/Xlib.h>
#endif
#endif

#include <mitsuami/mitsuami.hpp>
#include <type_traits>
#include <utility>
#include <vector>

// A Layout keeps its tracks' pointer, so it refuses a temporary vector.
template <class T, class = void>
struct TakesTracks : std::false_type {};
template <class T>
struct TakesTracks<T, std::void_t<decltype(std::declval<mimi::Layout&>()
                                               .gridRows(std::declval<T>()))>>
    : std::true_type {};
static_assert(TakesTracks<const std::vector<MimiTrack>&>::value, "");
static_assert(!TakesTracks<std::vector<MimiTrack>>::value, "");

// A request is a method of the kinds its node takes (kinds=): a window's.
struct Answered {
  void operator()() const {}
};
template <class N, class = void>
struct Captures : std::false_type {};
template <class N>
struct Captures<N, std::void_t<decltype(std::declval<const N&>().captureWindow(
                       "x.png", Answered{}))>> : std::true_type {};
static_assert(Captures<mimi::Window>::value, "");
static_assert(!Captures<mimi::Button>::value, "");

int main() {
  mimi::ApplicationInfo info;
  info.setId("com.example.Cxx17").setName("C++17");
#if !defined(__APPLE__)
  // An app that allows only a toolkit the library can't run (AppKit, off
  // macOS) isn't made: its author's choice beats the variant's.
  {
    mimi::ToolkitSelectionInfo appKitOnly;
    appKitOnly.setAllowedToolkits(mimi::ToolkitFlagBits::eAppkit);
    bool refused = false;
    try {
      mimi::App only(mimi::InstanceCreateInfo()
                         .setNext(&appKitOnly)
                         .setApplicationInfo(info));
    } catch (const mimi::Error& error) {
      refused = error.result() == mimi::Result::eErrorFeatureUnsupported;
    }
    if (!refused) return 1;
  }
#endif
  mimi::App app(info);
  mimi::Timer timer;
  bool failed = false;
  app.onReady([&] {
    auto window =
        app.window(mimi::WindowCreateInfo()
                       .setTitle("C++17")
                       .setSize({320, 0})
                       .setFlags(mimi::WindowCreateFlagBits::eDestroyOnClose)
                       .setSizing(mimi::WindowSizing::eFitContentHeight));
    auto row = window.add<mimi::Container>(
        mimi::Layout().direction(mimi::LayoutDirection::eRow).grow(1));
    auto check = row.add<mimi::Checkbox>(std::string("On"));
    check.onToggled(
        [](const mimi::ToggledEvent& event) { (void)event.checked; });
    check.setChecked(true);
    row.add<mimi::Button>("Cancel").setButtonRole(mimi::ButtonRole::eCancel);
    auto scroll = row.add<mimi::ScrollView>(
        mimi::ScrollViewCreateInfo().setAxes(mimi::ScrollAxes::eBoth));
    // content() is a mimi::Container: the registry says what kind it makes.
    mimi::Container content = scroll.content();
    content.add<mimi::Select>().setOptions({"One", "Two"});
    row.onNodeDestroyed([] {});
    // The instance's calls as the App's methods, and getters that fill
    // their struct's type: each throws if its call fails.
    (void)app.platformMetrics();
    (void)app.instanceTime();
    (void)app.language();
    (void)app.isExtensionEnabled("MIMI_ROP_testing");
    // A masked struct's setter names its field in the mask: a percent
    // style formats as one, which it wouldn't with the mask left empty.
    std::string percent = app.formatNumber(
        0.5, mimi::NumberFormat().setStyle(mimi::NumberStyle::ePercent));
    if (percent.find('5') == std::string::npos ||
        percent.find('%') == std::string::npos)
      failed = true;
    if (app.formatDateTime(0, mimi::DateTimeFormat()
                                  .setDateStyle(mimi::DateTimeStyle::eShort)
                                  .setTimeStyle(mimi::DateTimeStyle::eNone))
            .empty())
      failed = true;
    // The registry's helpers, with C++ enums.
    row.add<mimi::Container>(
        mimi::Layout().width(mimi::lengthPercent(50)).grow(1));
    MimiColor accent = mimi::colorSemantic(mimi::SemanticColor::eLabel);
    if (accent.semantic != MIMI_SEMANTIC_COLOR_LABEL) failed = true;
    if (row.layout().direction != MIMI_LAYOUT_DIRECTION_ROW) failed = true;
    // A parent's children replaced in one call, reordered here: what it had
    // that isn't in the list is kept, in no tree.
    auto list = row.add<mimi::Container>();
    auto first = list.add<mimi::Text>("first");
    auto second = list.add<mimi::Text>("second");
    list.setChildren({second, first});
    std::vector<mimi::Node> order = list.children();
    if (order.size() != 2 || order[0].handle() != second.handle() ||
        order[1].handle() != first.handle())
      failed = true;
    list.setChildren({first});
    if (list.children().size() != 1) failed = true;
    second.destroy();
    // Fields that share a mask bit are set together, so neither is sent as
    // zero.
    auto placed = row.add<mimi::Container>(mimi::Layout().position(
        mimi::Position::eAbsolute, mimi::edgesAll(mimi::lengthPoints(4))));
    MimiLayoutInfo laid = placed.layout();
    if (laid.position != MIMI_POSITION_ABSOLUTE ||
        laid.inset.top.unit != MIMI_LENGTH_UNIT_POINTS ||
        laid.inset.top.value != 4)
      failed = true;
    timer = app.timer(
        50, [&app] { app.requestExit(); }, mimi::TimerCreateFlagBits::eRepeat);
  });
  app.on<mimi::WindowCloseRequestedEvent>(
      [](const mimi::WindowCloseRequestedEvent&) {});
  try {
    int code = app.run();
    return failed ? 1 : code;
  } catch (const mimi::Error& error) {
    return error.result() == mimi::Result::eSuccess ? 0 : 1;
  }
}
