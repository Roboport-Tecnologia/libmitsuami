// mitsuami.hpp's requests, run: built and run by tests/build-systems.sh on a
// Broadway display, as C++20. A request answered through a handler, one
// cancelled, requests awaited in a mimi::Task (one cancelled by a timer through
// withRequest), a cancelled request's handle gone, and an exception escaping a
// Task reaching App::run(). Exits 1 if
// anything failed.
#include <cstdio>
#include <mitsuami/mitsuami.hpp>
#include <stdexcept>

#if !MIMI_HPP_COROUTINES
#error "tests/requests.cpp needs coroutines"
#endif

// An Answer is awaited where it's made: kept in a variable it doesn't
// co_await, as its call would be made with what may be gone by then.
template <class A>
concept AwaitsWhereMade =
    requires(A a) { static_cast<A&&>(a).operator co_await(); };
template <class A>
concept AwaitsFromVariable = requires(A& a) { a.operator co_await(); };
using ClipboardAnswer = mimi::detail::Answer<mimi::ClipboardTextReceivedEvent>;
static_assert(AwaitsWhereMade<ClipboardAnswer>);
static_assert(!AwaitsFromVariable<ClipboardAnswer>);

static int failed = 0;
#define CHECK(what)                                                   \
  do {                                                                \
    if (!(what)) {                                                    \
      std::fprintf(stderr, "requests.cpp:%d: %s\n", __LINE__, #what); \
      failed = 1;                                                     \
    }                                                                 \
  } while (0)

int main() {
  mimi::App app{{.id = "com.example.Requests", .name = "Requests"}};
  mimi::Window window;
  mimi::Request alert;
  int answered = 0;

  // Awaited, in a coroutine that a handler starts.
  auto awaits = [&]() -> mimi::Task {
    mimi::ClipboardTextReceivedEvent text = co_await app.requestClipboardText();
    CHECK(text.type == MIMI_TYPE_EVENT_DATA_CLIPBOARD_TEXT_RECEIVED);
    ++answered;
    mimi::RequestFinishedEvent capture = co_await window.captureWindow(
        std::filesystem::path("/nonexistent/folder") / "shot.png");
    CHECK(capture.type == MIMI_TYPE_EVENT_DATA_REQUEST_FINISHED);
    CHECK(capture.outcome != MIMI_REQUEST_OUTCOME_COMPLETED);  // no such folder
    ++answered;
    // Awaited with its handle given out: a timer cancels it meanwhile.
    mimi::Request shown;
    mimi::Timer cancel = app.timer(100, [&] {
      CHECK(shown);
      shown.cancel();
    });
    mimi::AlertButton ok{.title = "OK"};
    mimi::AlertAnsweredEvent awaited =
        co_await app
            .showAlert(mimi::AlertInfo{.window = window.handle(),
                                       .title = "Awaited",
                                       .buttonCount = 1,
                                       .buttons = ok.c()})
            .withRequest(shown);
    CHECK(awaited.outcome == MIMI_REQUEST_OUTCOME_CANCELLED);
    CHECK(!shown);  // answered: its handle is gone
    ++answered;
    // An exception escaping a Task ends the loop, and run() throws it.
    throw std::runtime_error("from the task");
  };

  app.onReady([&] {
    window = app.window({.title = "Requests", .size = {320, 200}});
    window.add<mimi::Text>("Requests");

    // A handler, and a cancel that hurries its answer.
    mimi::AlertButton ok{.title = "OK"};
    alert = app.showAlert(
        mimi::AlertInfo{.window = window.handle(),
                        .title = "Alert",
                        .buttonCount = 1,
                        .buttons = ok.c()},
        [&](const mimi::AlertAnsweredEvent& event) {
          CHECK(event.outcome == MIMI_REQUEST_OUTCOME_CANCELLED);
          CHECK(event.request == alert.handle());
          ++answered;
          // The answer ended it: its handle is gone.
          try {
            alert.cancel();
            CHECK(!"cancelled an answered request");
          } catch (const mimi::Error& error) {
            CHECK(error.result() == mimi::Result::eErrorHandleInvalid);
          }
        });
    CHECK(alert);
    alert.cancel();

    // A handler that takes nothing.
    app.requestClipboardText([&] { ++answered; });

    awaits();
  });

  try {
    app.run();
    CHECK(!"run() returned without the task's exception");
  } catch (const std::runtime_error& error) {
    CHECK(std::string(error.what()) == "from the task");
  }
  CHECK(answered == 5);
  return failed;
}
