// mitsuami.hpp in C++17, where structs are filled by chained setters: built
// and run by tests/build-systems.sh on a Broadway display: it makes a window
// and exits on a timer. It exercises what the counter
// doesn't: events with their data, timers, flags and the other create calls.
#include <string>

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
                                     .setFlags(mimi::WindowCreateFlagBits::DestroyOnClose)
                                     .setSizing(mimi::WindowSizing::FitContentHeight));
        auto row = window.add<mimi::Container>(mimi::Layout().direction(mimi::LayoutDirection::Row).grow(1));
        auto check = row.add<mimi::Checkbox>(std::string("On"));
        check.onToggled([](const mimi::ToggledEvent &event) { (void)event.checked; });
        check.setChecked(true);
        row.add<mimi::Button>("Cancel").setButtonRole(mimi::ButtonRole::Cancel);
        auto scroll = row.add<mimi::ScrollView>(mimi::ScrollViewCreateInfo().setAxes(mimi::ScrollAxes::Both));
        scroll.content().add<mimi::Select>().setOptions({"One", "Two"});
        row.onNodeDestroyed([] {});
        timer = app.timer(50, [&app] { app.requestExit(); }, mimi::TimerCreateFlagBits::Repeat);
    });
    app.on<mimi::WindowCloseRequestedEvent>([](const mimi::WindowCloseRequestedEvent &) {});
    try {
        return app.run();
    } catch (const mimi::Error &error) {
        return error.result() == mimi::Result::Success ? 0 : 1;
    }
}
