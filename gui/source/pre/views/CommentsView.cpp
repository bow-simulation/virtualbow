#include "CommentsView.hpp"
#include "Bindings.hpp"
#include <QVBoxLayout>

CommentsView::CommentsView(Document* document) {
    auto editor = new CustomTextEdit();
    editor->setWordWrapMode(QTextOption::NoWrap);
    editor->setPlaceholderText("Empty");
    bindText(editor, document, [](auto& bow) { return &bow.comment; }, "change comments");

    auto vbox = new QVBoxLayout(this);
    vbox->setContentsMargins(0, 0, 0, 0);
    vbox->addWidget(editor);
    setLayout(vbox);
}
