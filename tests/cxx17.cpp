// mitsuami.hpp in C++17, where structs are filled by chained setters: built
// and run by tests/build-systems.sh on a Broadway display: it makes a window
// and exits on a timer. It exercises what the counter
// doesn't: events with their data, timers, flags and the other create calls.
#include <string>

// Xlib first, as an app on MIMI_ROP_xlib_surface may have it: its macros
// (Success, None, Bool, Status) mustn't meet the header's names.
#if defined(__has_include)
#if __has_include(<X11/Xlib.h>)
#include <X11/Xlib.h>
#endif
#endif

#include <mitsuami/mitsuami.hpp>

int main()
{
    mimi::ApplicationInfo info;
    info.setId("com.example.Cxx17").setName("C++17");
    mimi::App app(info);
    mimi::Timer timer;
    app.onReady([&] {
        auto window = app.window(mimi::WindowCreateInfo()
                                     .setTitle("C++17")
                                     .setSize({320, 0})
                                     .setFlags(mimi::WindowCreateFlagBits::eDestroyOnClose)
                                     .setSizing(mimi::WindowSizing::eFitContentHeight));
        auto row = window.add<mimi::Container>(mimi::Layout().direction(mimi::LayoutDirection::eRow).grow(1));
        auto check = row.add<mimi::Checkbox>(std::string("On"));
        check.onToggled([](const mimi::ToggledEvent &event) { (void)event.checked; });
        check.setChecked(true);
        row.add<mimi::Button>("Cancel").setButtonRole(mimi::ButtonRole::eCancel);
        auto scroll = row.add<mimi::ScrollView>(mimi::ScrollViewCreateInfo().setAxes(mimi::ScrollAxes::eBoth));
        // content() is a mimi::Container: the registry says what kind it makes.
        mimi::Container content = scroll.content();
        content.add<mimi::Select>().setOptions({"One", "Two"});
        row.onNodeDestroyed([] {});
        timer = app.timer(50, [&app] { app.requestExit(); }, mimi::TimerCreateFlagBits::eRepeat);
    });
    app.on<mimi::WindowCloseRequestedEvent>([](const mimi::WindowCloseRequestedEvent &) {});
    try {
        return app.run();
    } catch (const mimi::Error &error) {
        return error.result() == mimi::Result::eSuccess ? 0 : 1;
    }
}
