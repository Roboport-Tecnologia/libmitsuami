// mitsuami_rop_extras.hpp, run: built and run by tests/build-systems.sh on a
// Broadway display when the library holds extras. It makes extras' controls
// with the classes, first in an App without MIMI_ROP_extras enabled (making
// one throws eErrorFunctionUnsupported), then with it, and exits on a
// timer. Exits 1 if anything failed.
#include <cstdio>

#include <mitsuami/mitsuami_rop_extras.hpp>

static int failed = 0;
#define CHECK(what)                                                                                                    \
    do {                                                                                                               \
        if (!(what)) {                                                                                                 \
            std::fprintf(stderr, "extras.cpp:%d: %s\n", __LINE__, #what);                                              \
            failed = 1;                                                                                                \
        }                                                                                                              \
    } while (0)

static void run(bool enabled)
{
    std::vector<const char *> extensions;
    if (enabled)
        extensions.push_back(MIMI_ROP_EXTRAS_EXTENSION_NAME);
    mimi::ApplicationInfo info;
    info.setId("com.example.ExtrasCxx").setName("Extras");
    mimi::App app(info, mimi::App::printMessage, extensions);
    mimi::Timer timer;
    app.onReady([&] {
        timer = app.timer(50, [&app] { app.requestExit(); });
        auto window = app.window(mimi::WindowCreateInfo().setTitle("Extras").setSize({320, 0}).setSizing(
            mimi::WindowSizing::eFitContentHeight));
        auto column = window.add<mimi::Container>(mimi::Layout().gap(mimi::Spacing::eMd));
        if (!enabled) {
            try {
                column.add<mimi::TextAreaROP>(mimi::TextAreaCreateInfoROP().setPlaceholder("Notes"));
                CHECK(!"made without the extension");
            } catch (const mimi::Error &error) {
                CHECK(error.result() == mimi::Result::eErrorFunctionUnsupported);
            }
            return;
        }
        auto notes = column.add<mimi::TextAreaROP>(mimi::TextAreaCreateInfoROP().setPlaceholder("Notes"),
                                                   mimi::Layout().grow(1));
        CHECK(notes && notes.area());
        CHECK(notes.setTextAreaValue(std::string("Some text")) == mimi::Result::eSuccess);
        // The registry doesn't say what kind area is: the app knows it's a text area.
        mimi::TextArea(app, notes.area().handle()).onTextChanged([] {});

        auto row = column.add<mimi::Container>(mimi::Layout().direction(mimi::LayoutDirection::eRow));
        auto input = row.add<mimi::TextInput>("Name");
        auto field = column.add<mimi::FieldWithErrorROP>(
            mimi::FieldWithErrorCreateInfoROP().setContent(row.handle()).setField(input.handle()));
        CHECK(field);
        CHECK(field.setFieldError("Required") == mimi::Result::eSuccess);
    });
    app.run();
}

int main()
{
    run(false);
    run(true);
    return failed;
}
