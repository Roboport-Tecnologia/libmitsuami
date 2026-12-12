/* mitsuami_rop_extras_helpers.h, run: built and run by tests/build-systems.sh
   on a Broadway display when the library holds extras. It makes extras'
   controls with the helpers, first without MIMI_ROP_extras enabled (they
   give MIMI_NULL_HANDLE), then with it, and exits on a timer. Exits 1 if
   anything failed. */
#include <stdio.h>

#include <mitsuami/mitsuami_rop_extras_helpers.h>

typedef struct Test {
    MimiInstance instance;
    int enabled;
    int failed;
} Test;

#define CHECK(test, what)                                                                                              \
    do {                                                                                                               \
        if (!(what)) {                                                                                                 \
            fprintf(stderr, "extras_helpers.c:%d: %s\n", __LINE__, #what);                                             \
            (test)->failed = 1;                                                                                        \
        }                                                                                                              \
    } while (0)

static void build(Test *test)
{
    MimiNode window = mimiWindow(test->instance, "Extras", .size = {320, 0},
                                 .sizing = MIMI_WINDOW_SIZING_FIT_CONTENT_HEIGHT);
    MimiNode column = mimiColumn(window, .gap = mimiLengthSpacing(MIMI_SPACING_MD));
    MimiNode area = MIMI_NULL_HANDLE;
    MimiNode notes = mimiTextAreaROP(column, "Notes", .area = &area, .grow = 1);
    if (!test->enabled) {
        CHECK(test, notes == MIMI_NULL_HANDLE);
        return;
    }
    CHECK(test, notes != MIMI_NULL_HANDLE && area != MIMI_NULL_HANDLE);
    CHECK(test, MIMI_SUCCEEDED(mimiSetTextAreaValueROP(notes, "Some text")));

    MimiNode input = mimiTextInput(MIMI_NULL_HANDLE, "");
    CHECK(test, input == MIMI_NULL_HANDLE); /* no parent: the instance is unknown */
    MimiNode row = mimiRow(column);
    input = mimiTextInput(row, "Name");
    MimiNode field = mimiFieldWithErrorROP(column, .content = row, .field = input);
    CHECK(test, field != MIMI_NULL_HANDLE);
    CHECK(test, MIMI_SUCCEEDED(mimiSetFieldErrorROP(field, "Required")));
}

static void on_event(const MimiEventDataBaseHeader *event, void *userData)
{
    Test *test = userData;
    if (event->type == MIMI_TYPE_EVENT_DATA_INSTANCE_READY) {
        build(test);
        MimiTimerCreateInfo timer = {.type = MIMI_TYPE_TIMER_CREATE_INFO, .intervalMilliseconds = 50};
        MimiTimer made;
        CHECK(test, MIMI_SUCCEEDED(mimiCreateTimer(test->instance, &timer, &made)));
    } else if (mimiEventAsTimerFired(event)) {
        mimiRequestExit(test->instance);
    }
}

static void on_message(MimiDebugMessageSeverityFlags severity, const MimiDebugMessengerCallbackData *data, void *userData)
{
    (void)severity;
    (void)userData;
    fprintf(stderr, "mitsuami: %s: %s\n", data->functionName, data->message);
}

static int run(Test *test)
{
    const char *extensions[] = {MIMI_ROP_EXTRAS_EXTENSION_NAME};
    MimiDebugMessengerCreateInfo messenger = {.type = MIMI_TYPE_DEBUG_MESSENGER_CREATE_INFO, .pfnUserCallback = on_message};
    MimiInstanceCreateInfo info = {
        .type = MIMI_TYPE_INSTANCE_CREATE_INFO,
        .next = &messenger,
        .applicationInfo = {.id = "com.example.Extras", .name = "Extras", .apiVersion = MIMI_CURRENT_API_VERSION},
        .enabledExtensionCount = test->enabled ? 1 : 0,
        .enabledExtensionNames = extensions,
        .pfnEventCallback = on_event,
        .userData = test,
    };
    MimiResult result = mimiCreateInstance(&info, &test->instance);
    if (MIMI_SUCCEEDED(result))
        result = mimiRunInstance(test->instance);
    mimiDestroyInstance(test->instance);
    return MIMI_FAILED(result) || test->failed;
}

int main(void)
{
    Test without = {0};
    Test with = {.enabled = 1};
    return run(&without) | run(&with);
}
