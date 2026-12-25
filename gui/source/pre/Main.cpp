#include "MainWindow.hpp"
#include "KeyEventFilter.hpp"
#include "AppInfo.hpp"
#include "solver/BowModel.hpp"
#include <iostream>

#include <QApplication>
#include <QCommandLineParser>

int main(int argc, char* argv[]) {
    QApplication::setOrganizationName(AppInfo::ORGANIZATION_NAME);
    QApplication::setOrganizationDomain(AppInfo::ORGANIZATION_DOMAIN);
    QApplication::setApplicationName(AppInfo::APPLICATION_NAME_GUI);
    QApplication::setApplicationDisplayName(AppInfo::APPLICATION_DISPLAY_NAME_GUI);
    QApplication::setApplicationVersion(AppInfo::APPLICATION_VERSION);
    QLocale::setDefault(QLocale::C);

    QApplication application(argc, argv);
    application.installEventFilter(new KeyEventFilter());

    QCommandLineParser parser;
    parser.addHelpOption();
    parser.addVersionOption();
    parser.addPositionalArgument("file", "Model file (.bow)");
    parser.process(application);

    QStringList args = parser.positionalArguments();
    if(args.size() > 1) {
        std::cerr << "Only one argument is accepted." << std::endl;
        return 1;
    }

    MainWindow window;
    window.show();
    if(args.size() == 1) {
        window.loadFromFile(args[0]);
    }

    return application.exec();
}
