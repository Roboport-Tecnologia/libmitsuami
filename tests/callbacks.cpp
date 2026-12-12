// mitsuami.hpp's callbacks, run: built and run by tests/build-systems.sh on a
// Broadway display. A list, a table and a tree whose rows lambdas build, and
// a drawn widget a lambda draws on a mimi::Canvas; then a row builder that
// throws, which ends the loop and makes App::run() throw. Exits 1 if
// anything failed.
//
// Each App runs in a process of its own: mitsuami c-api 6a3de99 still draws
// a destroyed instance's drawn widget in the next instance, with its freed
// callback (reported).
#include <cstdio>
#include <cstdlib>
#include <stdexcept>
#include <string>

#include <mitsuami/mitsuami.hpp>

static int failed = 0;
#define CHECK(what)                                                                                                    \
    do {                                                                                                               \
        if (!(what)) {                                                                                                 \
            std::fprintf(stderr, "callbacks.cpp:%d: %s\n", __LINE__, #what);                                           \
            failed = 1;                                                                                                \
        }                                                                                                              \
    } while (0)

static void built()
{
    mimi::ApplicationInfo info;
    info.setId("com.example.Callbacks").setName("Callbacks");
    mimi::App app(info);
    int rows = 0, cells = 0, branches = 0, draws = 0;
    mimi::Timer timer;
    app.onReady([&] {
        auto window = app.window(mimi::WindowCreateInfo().setTitle("Callbacks").setSize({480, 480}));
        auto column = window.add<mimi::Container>(mimi::Layout().grow(1));

        auto list = column.add<mimi::List>(
            [&](mimi::Node row, MimiRowKey key) {
                row.add<mimi::Text>("Row " + std::to_string(key));
                ++rows;
            },
            mimi::ListCreateInfo(), mimi::Layout().grow(1));
        CHECK(list);
        MimiRowKey keys[] = {1, 2, 3};
        CHECK(MIMI_SUCCEEDED(mimiSetRows(list.handle(), 3, keys)));

        MimiTableColumn columns[2] = {{MIMI_TYPE_TABLE_COLUMN, nullptr, "Name", 120, 0},
                                      {MIMI_TYPE_TABLE_COLUMN, nullptr, "Size", 80, 0}};
        auto table = column.add<mimi::Table>(
            [&](mimi::Node cell, MimiRowKey key, uint32_t index) {
                cell.add<mimi::Text>(std::to_string(key) + "." + std::to_string(index));
                ++cells;
            },
            mimi::TableCreateInfo().setColumnCount(2).setColumns(columns), mimi::Layout().grow(1));
        CHECK(table);
        CHECK(MIMI_SUCCEEDED(mimiSetRows(table.handle(), 3, keys)));

        auto tree = column.add<mimi::Tree>(
            [&](mimi::Node row, MimiRowKey key) {
                row.add<mimi::Text>("Branch " + std::to_string(key));
                ++branches;
            },
            mimi::TreeCreateInfo(), mimi::Layout().grow(1));
        MimiTreeItem roots[2] = {{MIMI_TYPE_TREE_ITEM, nullptr, 10, 0}, {MIMI_TYPE_TREE_ITEM, nullptr, 11, 0}};
        CHECK(MIMI_SUCCEEDED(mimiSetTreeRoots(tree.handle(), 2, roots)));

        auto drawn = column.add<mimi::Drawn>(
            [&](mimi::Canvas canvas, MimiExtent2Df size) {
                MimiColor accent{};
                accent.semantic = MIMI_SEMANTIC_COLOR_ACCENT;
                CHECK(canvas.drawRect({{0, 0}, {size.width, size.height}}, 4, accent, 0) == mimi::Result::eSuccess);
                std::vector<MimiPathElement> path(3);
                path[0].verb = MIMI_PATH_VERB_MOVE_TO;
                path[1].verb = MIMI_PATH_VERB_LINE_TO;
                path[1].points[0] = {size.width, size.height};
                path[2].verb = MIMI_PATH_VERB_CLOSE;
                CHECK(canvas.drawPath(path, accent, 1) == mimi::Result::eSuccess);
                ++draws;
            },
            mimi::DrawnCreateInfo().setSize({64, 64}));
        CHECK(drawn);

        timer = app.timer(300, [&app] { app.requestExit(); });
    });
    app.run();
    CHECK(rows >= 3);
    CHECK(cells >= 6);
    CHECK(branches >= 2);
    CHECK(draws >= 1);
}

static void thrown()
{
    mimi::ApplicationInfo info;
    info.setId("com.example.CallbacksThrow").setName("Callbacks");
    mimi::App app(info);
    mimi::Timer timer;
    app.onReady([&] {
        auto window = app.window(mimi::WindowCreateInfo().setTitle("Throws").setSize({320, 320}));
        auto list = window.add<mimi::List>([](mimi::Node, MimiRowKey) { throw std::runtime_error("from a row"); },
                                           mimi::ListCreateInfo(), mimi::Layout().grow(1));
        MimiRowKey key = 1;
        mimiSetRows(list.handle(), 1, &key);
        // If the row is never built, the loop still ends.
        timer = app.timer(2000, [&app] { app.requestExit(); });
    });
    try {
        app.run();
        CHECK(!"run() returned without the row's exception");
    } catch (const std::runtime_error &error) {
        CHECK(std::string(error.what()) == "from a row");
    }
}

int main(int argc, char **argv)
{
    if (argc > 1 && std::string(argv[1]) == "thrown") {
        thrown();
        return failed;
    }
    built();
    CHECK(std::system((std::string("\"") + argv[0] + "\" thrown").c_str()) == 0);
    return failed;
}
