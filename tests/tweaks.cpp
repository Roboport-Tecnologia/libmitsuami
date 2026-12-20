// The platforms' tweaks in C++, run: built and run by tests/build-systems.sh
// on a Broadway display. On the toolkit the library runs (mimi::getToolkit),
// with its native extension enabled, lambdas set with node.set<T>(f): one
// runs on its node and is given the native object; a later set frees the one
// before; set<T>() frees it; destroying the node frees it; the App frees what
// its nodes still had; a list keeps its row builder beside its tweak; and the
// other toolkits' tweaks fail and keep nothing. A lambda's capture says
// whether it was freed (a shared_ptr's count). Exits 1 if anything failed.
#include <cstdio>
#include <memory>
#include <mitsuami/mitsuami_rop_appkit_native.hpp>
#include <mitsuami/mitsuami_rop_gtk_native.hpp>
#include <mitsuami/mitsuami_rop_qt_native.hpp>
#include <mitsuami/mitsuami_rop_win32_native.hpp>
#include <mitsuami/mitsuami_rop_winui_native.hpp>
#include <type_traits>
#include <vector>

static int failed = 0;
#define CHECK(what)                                                 \
  do {                                                              \
    if (!(what)) {                                                  \
      std::fprintf(stderr, "tweaks.cpp:%d: %s\n", __LINE__, #what); \
      failed = 1;                                                   \
    }                                                               \
  } while (0)

// A tweak's type is set through any node, with a callable taking the node
// and the native object, and not with one that takes something else.
struct Takes {
  void operator()(mimi::Node, void*) const {}
};
template <class F, class = void>
struct Settable : std::false_type {};
template <class F>
struct Settable<F, std::void_t<decltype(mimi::GtkTweakROP::set(
                       std::declval<const mimi::Node&>(), std::declval<F>()))>>
    : std::true_type {};
static_assert(Settable<Takes>::value, "a callable taking the node and object");
static_assert(!Settable<int>::value, "not an int");

// Sets `Other`'s tweak, which isn't the running toolkit's: it fails, and
// what the lambda captured is freed.
template <class Other>
static void refused(const mimi::Node& node) {
  auto token = std::make_shared<int>();
  try {
    node.set<Other>([token](mimi::Node, void*) {});
    CHECK(!"another toolkit's tweak was set");
  } catch (const mimi::Error&) {
  }
  CHECK(token.use_count() == 1);
}

template <class Tweak, class... Others>
static void run(const char* extension) {
  const std::vector<const char*> extensions = {extension};
  mimi::ApplicationInfo info;
  info.setId("com.example.Tweaks").setName("Tweaks");
  auto kept = std::make_shared<int>();  // on a node the App ends with
  {
    mimi::App app(info, mimi::App::printMessage, extensions);
    auto first = std::make_shared<int>();
    auto second = std::make_shared<int>();
    auto removed = std::make_shared<int>();
    auto rows = std::make_shared<int>();
    int ran = 0, built = 0, ticks = 0;
    bool destroyed = false;
    mimi::Button button;
    mimi::Timer timer;
    app.onReady([&] {
      auto window = app.window(
          mimi::WindowCreateInfo().setTitle("Tweaks").setSize({320, 320}));
      auto column = window.add<mimi::Container>(mimi::Layout().grow(1));
      button = column.add<mimi::Button>("Tweaked");

      // Set, then replaced: the first is freed, the second kept.
      CHECK(button.set<Tweak>([first](mimi::Node, void*) {}) ==
            mimi::Result::eSuccess);
      CHECK(first.use_count() == 2);
      CHECK(button.set<Tweak>([second, &ran, handle = button.handle()](
                                  mimi::Node node, void* native) {
        if (node.handle() == handle && native) ++ran;
      }) == mimi::Result::eSuccess);
      CHECK(first.use_count() == 1);
      CHECK(second.use_count() == 2);

      // Taken away: freed.
      auto text = column.add<mimi::Text>("Untweaked");
      CHECK(text.set<Tweak>([removed](mimi::Node, void*) {}) ==
            mimi::Result::eSuccess);
      CHECK(text.set<Tweak>() == mimi::Result::eSuccess);
      CHECK(removed.use_count() == 1);

      // A list's tweak and its row builder are kept side by side.
      mimi::List list = column.add<mimi::List>(
          [rows, &built](mimi::Node row, MimiRowKey) {
            row.add<mimi::Text>("Row");
            ++built;
          },
          mimi::ListCreateInfo(), mimi::Layout().grow(1));
      CHECK(list.set<Tweak>([kept](mimi::Node, void*) {}) ==
            mimi::Result::eSuccess);
      CHECK(rows.use_count() == 2 && kept.use_count() == 2);
      CHECK(list.setRows({1, 2}) == mimi::Result::eSuccess);

      (refused<Others>(button), ...);

      // Once the button's tweak has run and the rows are built, the button
      // is destroyed, and its tweak freed with it; or after 5 s.
      timer = app.timer(
          50,
          [&] {
            if (destroyed || ++ticks == 100) {
              app.requestExit();
            } else if (ran > 0 && built >= 2) {
              CHECK(rows.use_count() == 2);  // its builder, beside its tweak
              button.destroy();
              destroyed = true;
            }
          },
          mimi::TimerCreateFlagBits::eRepeat);
    });
    app.run();
    CHECK(ran > 0);
    CHECK(built >= 2);
    CHECK(destroyed);
    CHECK(second.use_count() == 1);
  }
  CHECK(kept.use_count() == 1);
}

int main() {
  switch (mimi::getToolkit()) {
    case mimi::Toolkit::eGtk:
      run<mimi::GtkTweakROP, mimi::QtTweakROP, mimi::WinUiTweakROP,
          mimi::Win32TweakROP, mimi::AppKitTweakROP>(
          MIMI_ROP_GTK_NATIVE_EXTENSION_NAME);
      break;
    case mimi::Toolkit::eQt:
      run<mimi::QtTweakROP, mimi::GtkTweakROP, mimi::WinUiTweakROP,
          mimi::Win32TweakROP, mimi::AppKitTweakROP>(
          MIMI_ROP_QT_NATIVE_EXTENSION_NAME);
      break;
    case mimi::Toolkit::eWinui:
      run<mimi::WinUiTweakROP, mimi::GtkTweakROP, mimi::QtTweakROP,
          mimi::Win32TweakROP, mimi::AppKitTweakROP>(
          MIMI_ROP_WINUI_NATIVE_EXTENSION_NAME);
      break;
    case mimi::Toolkit::eWin32:
      run<mimi::Win32TweakROP, mimi::GtkTweakROP, mimi::QtTweakROP,
          mimi::WinUiTweakROP, mimi::AppKitTweakROP>(
          MIMI_ROP_WIN32_NATIVE_EXTENSION_NAME);
      break;
    case mimi::Toolkit::eAppkit:
      run<mimi::AppKitTweakROP, mimi::GtkTweakROP, mimi::QtTweakROP,
          mimi::WinUiTweakROP, mimi::Win32TweakROP>(
          MIMI_ROP_APPKIT_NATIVE_EXTENSION_NAME);
      break;
  }
  return failed;
}
