/* The counter of counter.c, with mitsuami_helpers.h: a constructor per kind,
   the layout by name, typed setters and event casts. */
#include <mitsuami/mitsuami_helpers.h>
#include <stdio.h>

typedef struct App {
  MimiInstance instance;
  MimiNode label;
  unsigned clicks;
} App;

static void build(App* app) {
  MimiNode window = mimiWindow(app->instance, "Counter", .size = {320, 0},
                               .sizing = MIMI_WINDOW_SIZING_FIT_CONTENT_HEIGHT);
  MimiNode column =
      mimiColumn(window, .gap = mimiLengthSpacing(MIMI_SPACING_MD),
                 .padding = mimiEdgesAll(mimiLengthSpacing(MIMI_SPACING_LG)));
  app->label = mimiText(column, "Not clicked yet");
  mimiButton(column, "Click me", app);
}

static void on_event(const MimiEventDataBaseHeader* event, void* userData) {
  App* app = userData;
  if (event->type == MIMI_TYPE_EVENT_DATA_INSTANCE_READY)
    build(app);
  else if (mimiEventAsClicked(event))
    mimiSetTextf(app->label, MIMI_TEXT_PROPERTY_TEXT, "Clicked %u times",
                 ++app->clicks);
}

static void on_message(MimiDebugMessageSeverityFlags severity,
                       const MimiDebugMessengerCallbackData* data,
                       void* userData) {
  (void)severity;
  (void)userData;
  fputs("mitsuami: ", stderr);
  fputs(data->functionName, stderr);
  fputs(": ", stderr);
  fputs(data->message, stderr);
  fputs("\n", stderr);
}

int main(void) {
  App app = {0};
  MimiDebugMessengerCreateInfo messenger = {
      .type = MIMI_TYPE_DEBUG_MESSENGER_CREATE_INFO,
      .pfnUserCallback = on_message,
  };
  MimiInstanceCreateInfo info = {
      .type = MIMI_TYPE_INSTANCE_CREATE_INFO,
      .next = &messenger,
      .applicationInfo = {.id = "com.example.Counter",
                          .name = "Counter",
                          .apiVersion = MIMI_CURRENT_API_VERSION},
      .pfnEventCallback = on_event,
      .userData = &app,
  };
  MimiResult result = mimiCreateInstance(&info, &app.instance);
  if (MIMI_SUCCEEDED(result)) result = mimiRunInstance(app.instance);
  mimiDestroyInstance(app.instance);
  if (MIMI_FAILED(result)) {
    char name[MIMI_MAX_RESULT_STRING_SIZE];
    mimiResultToString(result, name);
    fputs("mitsuami: ", stderr);
    fputs(name, stderr);
    fputs("\n", stderr);
    return 1;
  }
  return 0;
}
