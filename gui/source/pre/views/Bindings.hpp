#pragma once
#include "pre/models/Document.hpp"
#include "pre/models/Locators.hpp"
#include "pre/widgets/DoubleSpinBox.hpp"
#include "pre/widgets/IntegerSpinBox.hpp"
#include "pre/widgets/CustomTextEdit.hpp"
#include "pre/widgets/ColorButton.hpp"
#include "pre/utils/ColorConversion.hpp"
#include "pre/utils/IntegerRange.hpp"
#include <QComboBox>
#include <QSignalBlocker>
#include <memory>
#include <utility>

// Typed two-way bindings between editor widgets and parts of the bow data, which are specified by locators (see Locators.hpp).
//
// A binding keeps its widget up to date with the bow data, including changes from elsewhere and undo/redo,
// and turns the user's edits into undoable modifications via Document::modify(), shown with the given undo text in the undo/redo actions.

// Generic binding: setValue(value) shows a value in the editor, getValue() returns the value entered by the user,
// who signals the end of an edit with the edited signal.
template<typename Editor, typename Locator, typename GetValue, typename SetValue, typename Signal>
void bindEditor(Editor* editor, Document* document, Locator locate, const QString& undoText, GetValue getValue, SetValue setValue, Signal edited, MergeKey merge = {}) {
    auto update = [=] {
        if(auto value = locate(document->getBow())) {
            QSignalBlocker blocker(editor);
            setValue(*value);
        }
    };

    update();
    QObject::connect(document, &Document::bowChanged, editor, update);

    QObject::connect(editor, edited, editor, [=] {
        auto value = getValue();
        document->modify(undoText, [&](BowModel& bow) {
            if(auto target = locate(bow)) {
                *target = value;
            }
        }, merge);
    });
}

// Binds a spin box to a double value.
// Consecutive edits within a short time (e.g. scrolling) are merged into a single undo step.
template<typename Locator>
void bindDouble(DoubleSpinBox* editor, Document* document, Locator locate, const QString& undoText) {
    bindEditor(editor, document, locate, undoText,
        [=]{ return editor->value(); },
        [=](double value) { if(value != editor->value()) editor->setValue(value); },
        &DoubleSpinBox::contentModified,
        MergeKey{ .group = MergeKey::newGroup() }
    );
}

// Binds a spin box to an integer value.
// Consecutive edits within a short time (e.g. scrolling) are merged into a single undo step.
template<typename Locator>
void bindInteger(IntegerSpinBox* editor, Document* document, Locator locate, const QString& undoText) {
    bindEditor(editor, document, locate, undoText,
        [=]{ return editor->value(); },
        [=](int value) { if(value != editor->value()) editor->setValue(value); },
        &IntegerSpinBox::contentModified,
        MergeKey{ .group = MergeKey::newGroup() }
    );
}

// Binds a text edit to a string value. The value is modified when the text edit loses focus.
template<typename Locator>
void bindText(CustomTextEdit* editor, Document* document, Locator locate, const QString& undoText) {
    bindEditor(editor, document, locate, undoText,
        [=]{ return editor->toPlainText().toStdString(); },
        [=](const std::string& value) { if(QString::fromStdString(value) != editor->toPlainText()) editor->setPlainText(QString::fromStdString(value)); },
        &CustomTextEdit::editingFinished
    );
}

// Binds a combo box to a string value that is selected from the item texts.
// No item is selected if the value doesn't match any of them.
template<typename Locator>
void bindSelection(QComboBox* editor, Document* document, Locator locate, const QString& undoText) {
    bindEditor(editor, document, locate, undoText,
        [=]{ return editor->currentText().toStdString(); },
        [=](const std::string& value) { editor->setCurrentIndex(editor->findText(QString::fromStdString(value))); },
        &QComboBox::activated
    );
}

// Binds a combo box to the active alternative of a variant: The item index is the index of the alternative.
// Selecting an item replaces the variant with the value returned by create(index).
// Unlike the other bindings, the combo box still emits currentIndexChanged on updates, so that views can show
// the editors for the selected alternative.
template<typename Locator, typename Create>
void bindAlternative(QComboBox* editor, Document* document, Locator locate, const QString& undoText, Create create) {
    auto update = [=] {
        if(auto variant = locate(document->getBow())) {
            editor->setCurrentIndex(static_cast<int>(variant->index()));
        }
    };

    update();
    QObject::connect(document, &Document::bowChanged, editor, update);

    QObject::connect(editor, &QComboBox::activated, editor, [=](int index) {
        auto value = create(index);
        document->modify(undoText, [&](BowModel& bow) {
            if(auto target = locate(bow)) {
                *target = value;
            }
        });
    });
}

// Binds a color button to a color value.
// All changes made while the color dialog is open become a single undo step, or none if the dialog is canceled.
template<typename Locator>
void bindColor(ColorButton* editor, Document* document, Locator locate, const QString& undoText) {
    auto update = [=] {
        if(auto value = locate(document->getBow())) {
            editor->setColor(toQColor(*value));
        }
    };

    update();
    QObject::connect(document, &Document::bowChanged, editor, update);

    auto merge = std::make_shared<MergeKey>(MergeKey{ .windowMs = 0 });    // No time limit while the dialog is open
    QObject::connect(editor, &ColorButton::editingStarted, editor, [=] {
        merge->group = MergeKey::newGroup();
    });

    QObject::connect(editor, &ColorButton::colorEdited, editor, [=](const QColor& color) {
        document->modify(undoText, [&](BowModel& bow) {
            if(auto target = locate(bow)) {
                *target = fromQColor(color);
            }
        }, *merge);
    });
}

// Convenience functions that create a bound editor

template<typename Locator>
DoubleSpinBox* doubleEditor(Document* document, Locator locate, const QString& undoText, const Quantity& quantity, const DoubleRange& range, const QString& tooltip) {
    auto editor = new DoubleSpinBox(quantity, range);
    editor->setToolTip(tooltip);
    bindDouble(editor, document, locate, undoText);
    return editor;
}

template<typename Locator>
IntegerSpinBox* integerEditor(Document* document, Locator locate, const QString& undoText, const IntegerRange& range, const QString& tooltip) {
    auto editor = new IntegerSpinBox(range);
    editor->setToolTip(tooltip);
    bindInteger(editor, document, locate, undoText);
    return editor;
}

template<typename Locator>
ColorButton* colorEditor(Document* document, Locator locate, const QString& undoText, const QString& tooltip) {
    auto editor = new ColorButton();
    editor->setToolTip(tooltip);
    bindColor(editor, document, locate, undoText);
    return editor;
}

// Replaces the items of a combo box if they differ from the given ones, each consisting of a text and a tooltip.
// Doesn't keep the selected item in this case, so the selection has to be updated afterwards.
inline void updateItems(QComboBox* selectionBox, const QList<std::pair<QString, QString>>& items) {
    QList<std::pair<QString, QString>> previous;
    for(int i = 0; i < selectionBox->count(); ++i) {
        previous.append({selectionBox->itemText(i), selectionBox->itemData(i, Qt::ToolTipRole).toString()});
    }

    if(items != previous) {
        QSignalBlocker blocker(selectionBox);
        selectionBox->clear();
        for(const auto& [text, tooltip]: items) {
            selectionBox->addItem(text);
            selectionBox->setItemData(selectionBox->count() - 1, tooltip, Qt::ToolTipRole);
        }
    }
}

// Creates a combo box for selecting one of the given items, each consisting of a text and a tooltip.
// It still has to be bound with bindAlternative(), which usually depends on other editors that are created later.
inline QComboBox* createSelectionBox(const QString& tooltip, const QList<std::pair<QString, QString>>& items) {
    auto selectionBox = new QComboBox();
    selectionBox->setToolTip(tooltip);
    updateItems(selectionBox, items);

    return selectionBox;
}
