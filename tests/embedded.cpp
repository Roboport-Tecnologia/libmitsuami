// mitsuami.hpp's embedded mode, run: built and run by tests/build-systems.sh on
// a Broadway display. A host with a loop of its own turns the instance with
// pumpEvents() until it ends: the window is made on the first turn, a timer
// ends the app, INSTANCE_ENDED is the last event. Then a handler's exception
// ends a second embedded app and pumpEvents() throws it. Exits 1 if anything
// failed. Where the platform can't embed (WinUI), making the App fails with
// eErrorFeatureUnsupported, which is all there is to check.
#include <chrono>
#include <cstdio>
#include <stdexcept>
#include <string>

#include <mitsuami/mitsuami.hpp>

static int failed = 0;
#define CHECK(what)                                                                                                    \
    do {                                                                                                               \
        if (!(what)) {                                                                                                 \
            std::fprintf(stderr, "embedded.cpp:%d: %s\n", __LINE__, #what);                                            \
            failed = 1;                                                                                                \
        }                                                                                                              \
    } while (0)

static mimi::InstanceCreateInfo embedded(const char *id)
{
    mimi::InstanceCreateInfo info;
    MimiApplicationInfo application{};
    application.id = id;
    application.name = "Embedded";
    return info.setFlags(mimi::InstanceCreateFlagBits::eEmbedded).setApplicationInfo(application);
}

static void pumped()
{
    mimi::App app(embedded("com.example.Embedded"));
    CHECK(app.embedded());
    bool ready = false, ended = false;
    int turns = 0, timeouts = 0;
    mimi::Timer timer;
    app.onReady([&] {
        ready = true;
        auto window = app.window(mimi::WindowCreateInfo().setTitle("Embedded").setSize({240, 120}));
        window.add<mimi::Text>("Pumped by its host");
        timer = app.timer(200, [&app] { app.requestExit(); });
    });
    app.on<mimi::InstanceEndedEvent>([&] {
        CHECK(!ended);
        ended = true;
    });
    // The host's frames: the instance gets a turn in each.
    while (!app.ended() && turns < 1000) {
        if (app.pumpEvents(std::chrono::milliseconds(10)) == mimi::Result::eTimeoutExpired)
            ++timeouts;
        ++turns;
    }
    CHECK(ready);
    CHECK(ended && app.ended());
    CHECK(turns < 1000);
    // run() is for an instance that owns its loop.
    try {
        app.run();
        CHECK(!"run() ran an embedded instance");
    } catch (const mimi::Error &error) {
        CHECK(error.result() == mimi::Result::eErrorCallOrderInvalid);
    }
    (void)timeouts;
}

static void thrown()
{
    mimi::App app(embedded("com.example.EmbeddedThrows"));
    mimi::Timer timer;
    app.onReady([&] {
        app.window(mimi::WindowCreateInfo().setTitle("Throws").setSize({240, 120}));
        timer = app.timer(50, [] { throw std::runtime_error("from a timer"); });
    });
    bool caught = false;
    for (int turn = 0; turn < 1000 && !app.ended(); ++turn) {
        try {
            app.pumpEvents(std::chrono::milliseconds(10));
        } catch (const std::runtime_error &error) {
            CHECK(std::string(error.what()) == "from a timer");
            caught = true;
        }
    }
    CHECK(caught);
    CHECK(app.ended()); // the exception ended the app
}

int main()
{
    try {
        mimi::App probe(embedded("com.example.EmbeddedProbe"));
    } catch (const mimi::Error &error) {
        CHECK(error.result() == mimi::Result::eErrorFeatureUnsupported);
        std::fprintf(stderr, "embedded.cpp: this platform can't embed: only that was checked\n");
        return failed;
    }
    pumped();
    thrown();
    return failed;
}
