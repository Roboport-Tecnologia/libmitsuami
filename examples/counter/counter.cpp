// The counter of counter.c, with mitsuami.hpp: an App that owns the instance,
// a class per kind of node, and lambdas for events.
#include <mitsuami/mitsuami.hpp>
#include <string>

int main() {
  mimi::App app{{.id = "com.example.Counter", .name = "Counter"}};
  unsigned clicks = 0;
  app.onReady([&] {
    auto window = app.window({.title = "Counter",
                              .size = {320, 0},
                              .sizing = mimi::WindowSizing::eFitContentHeight});
    auto column = window.addColumn(
        mimi::Layout{}.gap(mimi::Spacing::eMd).padding(mimi::Spacing::eLg));
    auto label = column.addText("Not clicked yet");
    column.addButton("Click me").onClicked([&clicks, label] {
      label.setText("Clicked " + std::to_string(++clicks) + " times");
    });
  });
  return app.run();
}
