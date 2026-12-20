// mitsuami.hpp's callbacks, run: built and run by tests/build-systems.sh on a
// Broadway display. A list, a table and a tree whose rows lambdas build, and
// a drawn widget a lambda draws on a mimi::Canvas, through the methods each
// kind's class has (setRows, setTreeRoots, children…); then a row builder that
// throws, which ends the loop and makes App::run() throw. Exits 1 if
// anything failed. Both Apps run in one process, one after the other: none
// of the first's callbacks may run in the second.
#include <cstdio>
#include <mitsuami/mitsuami.hpp>
#include <stdexcept>
#include <string>
#include <type_traits>
#include <utility>
#include <vector>

// Whether T has a setButtonMenu(items): the per-target menu methods are on
// the classes of the kinds the registry says take that target.
template <class T, class = void>
struct HasButtonMenu : std::false_type {};
template <class T>
struct HasButtonMenu<T, std::void_t<decltype(std::declval<T>().setButtonMenu(
                            std::vector<MimiMenuItem>()))>> : std::true_type {};
static_assert(HasButtonMenu<mimi::MenuButton>::value, "a menu button's menu");
static_assert(HasButtonMenu<mimi::SplitButton>::value, "a split button's");
static_assert(!HasButtonMenu<mimi::Text>::value, "a text has no button menu");
static_assert(!HasButtonMenu<mimi::Node>::value, "nor does any node");

static int failed = 0;
#define CHECK(what)                                                    \
  do {                                                                 \
    if (!(what)) {                                                     \
      std::fprintf(stderr, "callbacks.cpp:%d: %s\n", __LINE__, #what); \
      failed = 1;                                                      \
    }                                                                  \
  } while (0)

static void built() {
  mimi::ApplicationInfo info;
  info.setId("com.example.Callbacks").setName("Callbacks");
  mimi::App app(info);
  int rows = 0, cells = 0, branches = 0, draws = 0;
  // Win32's Tree has no rows yet (a gap mitsuami lists): an empty host, which
  // builds no branches. Check them there too once it has.
  const int wantBranches = mimi::getToolkit() == mimi::Toolkit::eWin32 ? 0 : 2;
  mimi::Timer timer;
  app.onReady([&] {
    auto window = app.window(
        mimi::WindowCreateInfo().setTitle("Callbacks").setSize({480, 480}));
    auto column = window.add<mimi::Container>(mimi::Layout().grow(1));

    auto list = column.add<mimi::List>(
        [&](mimi::Node row, MimiRowKey key) {
          row.add<mimi::Text>("Row " + std::to_string(key));
          ++rows;
        },
        mimi::ListCreateInfo(), mimi::Layout().grow(1));
    CHECK(list);
    CHECK(list.setRows({1, 2, 3}) == mimi::Result::eSuccess);
    // Its selection, set and read back.
    CHECK(list.setRowSelection({2}) == mimi::Result::eSuccess);
    CHECK(list.rowSelection() == std::vector<MimiRowKey>{2});
    // Paths as std::filesystem::path: a row's file, a file icon's.
    CHECK(list.setRowFiles({1, 2}, {std::filesystem::temp_directory_path(),
                                    std::filesystem::path("/")}) ==
          mimi::Result::eSuccess);
    // A menu per target, as the registry's kinds= on each says: a button
    // menu on a menu button, a context menu on any node.
    std::vector<MimiMenuItem> items(1);
    items[0].type = MIMI_TYPE_MENU_ITEM;
    items[0].kind = MIMI_MENU_ITEM_KIND_ITEM;
    items[0].id = 1;
    items[0].title = "Open";
    auto menuButton = column.addMenuButton("Menu");
    CHECK(menuButton.setButtonMenu(items) == mimi::Result::eSuccess);
    menuButton.destroy();  // the column's children are counted below
    CHECK(list.setContextMenu(items) == mimi::Result::eSuccess);
    auto icon = column.add<mimi::FileIcon>();
    icon.setLabel("Temporary files");
    CHECK(icon.setFile(std::filesystem::temp_directory_path()) ==
          mimi::Result::eSuccess);

    MimiTableColumn columns[2] = {
        {MIMI_TYPE_TABLE_COLUMN, nullptr, "Name", 120, 0},
        {MIMI_TYPE_TABLE_COLUMN, nullptr, "Size", 80, 0}};
    auto table = column.add<mimi::Table>(
        [&](mimi::Node cell, MimiRowKey key, uint32_t index) {
          cell.add<mimi::Text>(std::to_string(key) + "." +
                               std::to_string(index));
          ++cells;
        },
        mimi::TableCreateInfo().setColumnCount(2).setColumns(columns),
        mimi::Layout().grow(1));
    CHECK(table);
    CHECK(table.setRows({1, 2, 3}) == mimi::Result::eSuccess);

    auto tree = column.add<mimi::Tree>(
        [&](mimi::Node row, MimiRowKey key) {
          row.add<mimi::Text>("Branch " + std::to_string(key));
          ++branches;
        },
        mimi::TreeCreateInfo(), mimi::Layout().grow(1));
    MimiTreeItem roots[2] = {{MIMI_TYPE_TREE_ITEM, nullptr, 10, 0},
                             {MIMI_TYPE_TREE_ITEM, nullptr, 11, 0}};
    CHECK(tree.setTreeRoots({roots[0], roots[1]}) == mimi::Result::eSuccess);

    auto drawn = column.add<mimi::Drawn>(
        [&](mimi::Canvas canvas, MimiExtent2Df size) {
          MimiColor accent{};
          accent.semantic = MIMI_SEMANTIC_COLOR_ACCENT;
          CHECK(canvas.drawRect({{0, 0}, {size.width, size.height}}, 4, accent,
                                0) == mimi::Result::eSuccess);
          std::vector<MimiPathElement> path(3);
          path[0].verb = MIMI_PATH_VERB_MOVE_TO;
          path[1].verb = MIMI_PATH_VERB_LINE_TO;
          path[1].points[0] = {size.width, size.height};
          path[2].verb = MIMI_PATH_VERB_CLOSE;
          CHECK(canvas.drawPath(path, accent, 1) == mimi::Result::eSuccess);
          ++draws;
        },
        mimi::DrawnCreateInfo().setSize({64, 64}),
        mimi::Layout().aspectRatio(1).justifySelf(mimi::Align::eCenter));
    CHECK(drawn);
    CHECK(drawn.redraw() == mimi::Result::eSuccess);
    // A node is valid until it's destroyed, and asking says nothing.
    auto gone = column.addText("Gone soon");
    CHECK(gone.isNodeValid());
    gone.destroy();
    CHECK(!gone.isNodeValid());

    // What every node has: its parent, children and kind.
    CHECK(list.parent() == column);
    CHECK(list.nodeKind() == mimi::NodeKind::eList);
    std::vector<mimi::Node> children = column.children();
    CHECK(children.size() == 5 && children[0] == list && children[4] == drawn);

    // The loop ends once every builder has run, or after 5 s. A platform
    // builds rows as it lays them out, which can take several frames: XAML
    // had built 4 of the table's 6 cells at 300 ms.
    timer = app.timer(
        50,
        [&, ticks = 0]() mutable {
          bool done =
              rows >= 3 && cells >= 6 && branches >= wantBranches && draws >= 1;
          if (done || ++ticks == 100) app.requestExit();
        },
        mimi::TimerCreateFlagBits::eRepeat);
  });
  app.run();
  CHECK(rows >= 3);
  CHECK(cells >= 6);
  CHECK(branches >= wantBranches);
  CHECK(draws >= 1);
}

static void thrown() {
  mimi::ApplicationInfo info;
  info.setId("com.example.CallbacksThrow").setName("Callbacks");
  mimi::App app(info);
  mimi::Timer timer;
  app.onReady([&] {
    auto window = app.window(
        mimi::WindowCreateInfo().setTitle("Throws").setSize({320, 320}));
    auto list = window.add<mimi::List>(
        [](mimi::Node, MimiRowKey) { throw std::runtime_error("from a row"); },
        mimi::ListCreateInfo(), mimi::Layout().grow(1));
    list.setRows({1});
    // If the row is never built, the loop still ends.
    timer = app.timer(2000, [&app] { app.requestExit(); });
  });
  try {
    app.run();
    CHECK(!"run() returned without the row's exception");
  } catch (const std::runtime_error& error) {
    CHECK(std::string(error.what()) == "from a row");
  }
}

int main() {
  built();
  thrown();
  return failed;
}
