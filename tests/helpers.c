/* mitsuami_helpers.h, run: built and run by tests/build-systems.sh on a
   Broadway display. It makes a window with the helpers, checks what they
   made, and exits on a timer. Exits 1 if anything failed. */
#include <mitsuami/mitsuami_helpers.h>
#include <stdio.h>
#include <string.h>

typedef struct Test {
  MimiInstance instance;
  int failed;
} Test;

/* The line as a string: the message is made at compile time. */
#define LINE_(line) LINE2_(line)
#define LINE2_(line) #line

#define CHECK(test, what)                                          \
  do {                                                             \
    if (!(what)) {                                                 \
      fputs(__FILE__ ":" LINE_(__LINE__) ": " #what "\n", stderr); \
      (test)->failed = 1;                                          \
    }                                                              \
  } while (0)

static void build_row(MimiNode list, MimiNode row, MimiRowKey key,
                      void* userData) {
  (void)list;
  (void)key;
  (void)userData;
  mimiText(row, "Row");
}

static void build(Test* test) {
  MimiNode window = mimiWindow(test->instance, "Helpers", .size = {320, 0},
                               .sizing = MIMI_WINDOW_SIZING_FIT_CONTENT_HEIGHT);
  CHECK(test, window != MIMI_NULL_HANDLE);
  MimiNode row =
      mimiRow(window, .gap = mimiLengthSpacing(MIMI_SPACING_MD), .grow = 1);
  CHECK(test, row != MIMI_NULL_HANDLE);
  MimiNode label = mimiText(row, "Text");
  CHECK(test, MIMI_SUCCEEDED(mimiSetTextf(label, MIMI_TEXT_PROPERTY_TEXT,
                                          "%d and %s", 1, "two")));
  CHECK(test, MIMI_SUCCEEDED(mimiSetFontWeight(label, MIMI_FONT_WEIGHT_BOLD)));
  MimiNode button = mimiButton(row, "Cancel", test);
  CHECK(test,
        MIMI_SUCCEEDED(mimiSetButtonRole(button, MIMI_BUTTON_ROLE_CANCEL)));
  /* A property its kind doesn't take is refused. */
  CHECK(test,
        mimiSetChecked(label, MIMI_TRUE) == MIMI_ERROR_VALIDATION_FAILURE);
  MimiNode content = MIMI_NULL_HANDLE;
  MimiNode scroll = mimiScrollView(row, .content = &content,
                                   .axes = MIMI_SCROLL_AXES_BOTH, .grow = 1);
  CHECK(test, scroll != MIMI_NULL_HANDLE && content != MIMI_NULL_HANDLE);
  const char* options[] = {"One", "Two"};
  MimiNode select = mimiSelect(content);
  CHECK(test, MIMI_SUCCEEDED(mimiSetOptions(select, 2, options)));
  /* A constructor that fails gives MIMI_NULL_HANDLE. */
  CHECK(test, mimiText(MIMI_NULL_HANDLE, "No parent") == MIMI_NULL_HANDLE);

  uint32_t count = 0;
  MimiNode* children = mimiEnumerateChildrenAlloc(row, &count);
  CHECK(test, children && count == 3 && children[0] == label &&
                  children[2] == scroll);
  free(children);
  char* language = mimiGetLanguageAlloc(test->instance);
  CHECK(test, language && strlen(language) > 0);
  free(language);

  MimiMenuItem items[] = {MIMI_MENU_ITEM(1, "Open"), MIMI_MENU_SEPARATOR,
                          MIMI_MENU_SUBMENU("Recent"),
                          MIMI_MENU_ITEM(2, "notes.txt", .disabled = MIMI_TRUE),
                          MIMI_MENU_SUBMENU_END};
  CHECK(test, MIMI_SUCCEEDED(mimiSetMenu(button, MIMI_MENU_TARGET_CONTEXT_MENU,
                                         5, items)));

  /* A two-call getter in one: a list's selection. */
  MimiNode list = mimiList(row, .pfnBuildRow = build_row);
  MimiRowKey keys[] = {1, 2, 3};
  CHECK(test, MIMI_SUCCEEDED(mimiSetRows(list, 3, keys)));
  CHECK(test, MIMI_SUCCEEDED(mimiSetRowSelection(list, 1, &keys[1])));
  uint32_t selected = 0;
  MimiRowKey* selection = mimiGetRowSelectionAlloc(list, &selected);
  CHECK(test, selection && selected == 1 && selection[0] == 2);
  free(selection);

  /* One layout field at a time. */
  CHECK(test, MIMI_SUCCEEDED(mimiSetGrow(scroll, 2)));
  MimiNode square = mimiContainer(row, .aspectRatio = 1,
                                  .gridColumn = {.start = 1, .span = 2});
  CHECK(test, square != MIMI_NULL_HANDLE);
  CHECK(test, MIMI_SUCCEEDED(mimiSetJustifySelf(square, MIMI_ALIGN_CENTER)));
  CHECK(test, MIMI_SUCCEEDED(mimiSetHidden(label, MIMI_TRUE)));
  CHECK(test, MIMI_SUCCEEDED(mimiSetHidden(label, MIMI_FALSE)));

  /* A sidebar's sections, as literals. */
  MimiNode sidebar = mimiSidebar(window);
  CHECK(test, sidebar != MIMI_NULL_HANDLE);
  MimiSidebarItem controls[] = {MIMI_SIDEBAR_ITEM("Button", .icon = "button"),
                                MIMI_SIDEBAR_ITEM("Switch")};
  MimiSidebarSection sections[] = {
      MIMI_SIDEBAR_SECTION("Controls", controls, 2)};
  CHECK(test, MIMI_SUCCEEDED(mimiSetSidebarSections(sidebar, 1, sections)));

  /* The timer that ends the test, by its constructor. */
  CHECK(test, mimiTimer(test->instance, 50) != MIMI_NULL_HANDLE);
}

static void on_event(const MimiEventDataBaseHeader* event, void* userData) {
  Test* test = userData;
  if (event->type == MIMI_TYPE_EVENT_DATA_INSTANCE_READY) {
    CHECK(test, mimiEventAsClicked(event) == NULL);
    build(test);
  } else if (mimiEventAsTimerFired(event)) {
    mimiRequestExit(test->instance);
  }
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
  Test test = {0};
  MimiDebugMessengerCreateInfo messenger = {
      .type = MIMI_TYPE_DEBUG_MESSENGER_CREATE_INFO,
      .pfnUserCallback = on_message};
  MimiInstanceCreateInfo info = {
      .type = MIMI_TYPE_INSTANCE_CREATE_INFO,
      .next = &messenger,
      .applicationInfo = {.id = "com.example.Helpers",
                          .name = "Helpers",
                          .apiVersion = MIMI_CURRENT_API_VERSION},
      .pfnEventCallback = on_event,
      .userData = &test,
  };
  MimiResult result = mimiCreateInstance(&info, &test.instance);
  if (MIMI_SUCCEEDED(result)) result = mimiRunInstance(test.instance);
  mimiDestroyInstance(test.instance);
  return MIMI_FAILED(result) || test.failed;
}
