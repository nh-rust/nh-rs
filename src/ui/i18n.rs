//! Runtime localization for the user interface.

use std::sync::atomic::{AtomicU8, Ordering};

use crate::settings::LanguageSetting;

const RUSSIAN: u8 = 0;
const ENGLISH: u8 = 1;
static LANGUAGE: AtomicU8 = AtomicU8::new(RUSSIAN);

/// Applies a language setting and returns the resolved language.
pub fn set_language(setting: LanguageSetting) -> LanguageSetting {
    let resolved = match setting {
        LanguageSetting::System => system_language(),
        explicit => explicit,
    };
    let (language, locale) = match resolved {
        LanguageSetting::Russian => (RUSSIAN, "ru"),
        _ => (ENGLISH, "en"),
    };
    LANGUAGE.store(language, Ordering::Relaxed);
    gpui_component::set_locale(locale);
    resolved
}

/// Returns the language currently rendered by the application.
pub fn current_language() -> LanguageSetting {
    if LANGUAGE.load(Ordering::Relaxed) == RUSSIAN {
        LanguageSetting::Russian
    } else {
        LanguageSetting::English
    }
}

/// Detects Russian from the process locale. Other locales use English.
pub fn system_language() -> LanguageSetting {
    let locale = sys_locale::get_locale().unwrap_or_default();
    system_language_from_locale(&locale)
}

/// Translates a UI key to an owned string.
pub fn tr(russian: &str) -> String {
    translate(russian).to_owned()
}

/// Translates a static label for GPUI APIs that require a static lifetime.
pub fn tr_static(russian: &'static str) -> &'static str {
    translate(russian)
}

fn translate(russian: &str) -> &str {
    match current_language() {
        LanguageSetting::Russian => russian,
        _ => english(russian).unwrap_or(russian),
    }
}

/// Current coverage of the built-in English UI strings.
pub const TRANSLATION_PERCENT: u8 = 100;

/// Formats the full sentence in the active language with the same arguments for both locales.
macro_rules! tr_format {
    ($russian:literal, $english:literal $(, $($args:tt)+)?) => {{
        if $crate::ui::i18n::current_language() == $crate::settings::LanguageSetting::English {
            format!($english $(, $($args)+)?)
        } else {
            format!($russian $(, $($args)+)?)
        }
    }};
}
pub(crate) use tr_format;

fn english(text: &str) -> Option<&'static str> {
    Some(match text {
        "К карточке манги" => "Back to gallery",
        "Лимиты API" => "API limits",
        "Отменить проверку" => "Cancel check",
        "Проверка отменена" => "Check cancelled",
        "подробности скрыты" => "details hidden",
        "Настройки" => "Settings",
        "Каталог" => "Catalog",
        "Популярно сейчас" => "Trending now",
        "Группа:" => "Group:",
        "Пародия:" => "Parody:",
        "Категория:" => "Category:",
        "Язык:" => "Language:",
        "Персонажи:" => "Characters:",
        "Интерфейс" => "Interface",
        "Язык" => "Language",
        "Язык системы доступен в приложении:" => {
            "Your system language is available:"
        }
        "Переключить" => "Switch",
        "Язык интерфейса изменён." => "Interface language changed.",
        "Язык изменён, но не удалось сохранить настройку." => {
            "The language changed, but the setting could not be saved."
        }
        "Скопировать ссылку" => "Copy link",
        "Ссылка скопирована" => "Link copied",
        "Открыть в браузере" => "Open in browser",
        "Системный трей" => "System tray",
        "Показывать иконку в трее" => "Show tray icon",
        "Сворачивать в трей при закрытии" => "Close to tray",
        "Запускать при входе в систему" => "Start at sign-in",
        "Системный трей недоступен в текущем окружении." => {
            "The system tray is unavailable in the current desktop environment."
        }
        "Не удалось изменить автозапуск." => {
            "Could not change login startup."
        }
        "Не удалось сохранить настройки трея." => {
            "Could not save tray settings."
        }
        "Открыть nh-rs" => "Open nh-rs",
        "Выйти из nh-rs" => "Sign out of nh-rs",
        "Закрыть nh-rs" => "Quit nh-rs",
        "Выйти из текущего аккаунта?" => "Sign out of the current account?",
        "Сохранённый API-ключ будет удалён, а nh-rs закроется. При следующем запуске потребуется ввести ключ заново." => {
            "Your saved API key will be removed and nh-rs will quit. You will need to enter a key the next time you start nh-rs."
        }
        "Не удалось удалить API-ключ. Выход не выполнен." => {
            "Could not remove the API key. You are still signed in."
        }
        "Доступно обновление nh-rs" => "A nh-rs update is available",
        "Не удалось скопировать ссылку автоматически. Скопируйте её в разделе «Локальный доступ»." => {
            "The link could not be copied automatically. Copy it in Local access."
        }
        "Чтение и каталог" => "Reading and library",
        "Загрузки и хранилище" => "Downloads and storage",
        "Подключение" => "Connection",
        "Локальный доступ" => "Local access",
        "Одноразовая ссылка больше не действует." => {
            "The one-time link is no longer valid."
        }
        "Обновите на версию с поддержкой local-web" => {
            "Upgrade to a version with local-web support"
        }
        #[cfg(feature = "local-web")]
        "Используйте только доверенную локальную сеть. HTTP не шифрует страницы и данные сессии: другие участники сети могут их перехватить." => {
            "Use only a trusted local network. HTTP does not encrypt pages or session data: other devices on the network may intercept them."
        }
        #[cfg(feature = "local-web")]
        "Копировать одноразовую ссылку" => "Copy one-time link",
        #[cfg(feature = "local-web")]
        "Отсканируйте QR-код камерой телефона." => {
            "Scan the QR code with your phone’s camera."
        }
        #[cfg(feature = "local-web")]
        "Новая ссылка и QR-код" => "New link and QR code",
        #[cfg(feature = "local-web")]
        "Отключить все устройства" => "Disconnect all devices",
        #[cfg(feature = "local-web")]
        "Выключить локальный доступ" => "Turn off local access",
        #[cfg(feature = "local-web")]
        "Включить локальный доступ" => "Turn on local access",
        #[cfg(feature = "local-web")]
        "Проверка локальной сети…" => "Checking the local network…",
        #[cfg(feature = "local-web")]
        "Показать доступные адреса" => "Show available addresses",
        #[cfg(feature = "local-web")]
        "Скрыть список адресов" => "Hide address list",
        #[cfg(feature = "local-web")]
        "Выбрать по умолчанию" => "Set as default",
        #[cfg(feature = "local-web")]
        "Сброс адреса по умолчанию" => "Reset default address",
        #[cfg(feature = "local-web")]
        "Адрес сети по умолчанию недоступен. Выберите другой адрес." => {
            "The default network address is unavailable. Select a different address."
        }
        #[cfg(feature = "local-web")]
        "Не удалось сохранить адрес сети по умолчанию." => {
            "Could not save the default network address."
        }
        #[cfg(feature = "local-web")]
        "Выберите адрес сети, к которой подключён телефон." => {
            "Select the address on the network your phone is connected to."
        }
        #[cfg(feature = "local-web")]
        "Не найден подходящий частный IPv4-адрес." => {
            "No suitable private IPv4 address found."
        }
        #[cfg(feature = "local-web")]
        "Не удалось определить локальные адреса." => {
            "Could not determine local addresses."
        }
        #[cfg(feature = "local-web")]
        "Не удалось запустить локальный сервер." => {
            "Could not start the local server."
        }
        #[cfg(feature = "local-web")]
        "Локальный сервер остановился. Проверьте подключение к сети." => {
            "The local server stopped. Check the network connection."
        }
        #[cfg(feature = "local-web")]
        "Не удалось создать одноразовую ссылку." => {
            "Could not create a one-time link."
        }
        "Аккаунт" => "Account",
        "Изменения в этом разделе применяются сразу." => {
            "Changes in this section take effect immediately."
        }
        "Параметры чтения применяются при следующем открытии читалки." => {
            "Reading preferences apply the next time you open the reader."
        }
        "Вертикальная прокрутка" => "Vertical scrolling",
        "Постранично" => "Page by page",
        "Справа налево в постраничном режиме" => {
            "Right-to-left in page mode"
        }
        "Язык, исключения и число страниц действуют в каталоге, поиске и разделе «Популярно сейчас». Сортировка действует в поиске и списках по тегу." => {
            "Language, exclusions, and page count apply in the library, search, and Trending now. Sorting applies to search and tag lists."
        }
        "Есть неприменённые изменения." => "There are unapplied changes.",
        "Системный прокси" => "System proxy",
        "Без прокси" => "No proxy",
        "Укажите имя сервера или IP без схемы и порт от 1 до 65535." => {
            "Enter a hostname or IP address without a scheme and a port between 1 and 65535."
        }
        "Проверьте формат логина и пароля прокси." => {
            "Check the proxy username and password format."
        }
        "Введите пароль прокси." => "Enter the proxy password.",
        "Запись пароля недоступна. Введите пароль и при необходимости отключите его сохранение." => {
            "The stored password is unavailable. Enter the password and turn off saving it if necessary."
        }
        "Не удалось создать подключение." => {
            "Could not create the connection."
        }
        "API доступен с этими настройками." => {
            "The API is reachable with these settings."
        }
        "Прокси не принял учётные данные." => {
            "The proxy rejected the credentials."
        }
        "Время ожидания соединения истекло." => {
            "The connection timed out."
        }
        "Не удалось подключиться. Проверьте адрес, доступность сервера и настройки прокси." => {
            "Could not connect. Check the address, server availability, and proxy settings."
        }
        "Подключение применено." => "Connection settings applied.",
        "Проверка соединения…" => "Checking connection…",
        "Применение подключения…" => "Applying connection settings…",
        "Сервер" => "Server",
        "Имя сервера или IP" => "Hostname or IP address",
        "Порт" => "Port",
        "Например, 8080" => "For example, 8080",
        "Логин прокси" => "Proxy username",
        "Пароль прокси" => "Proxy password",
        "Необязательно" => "Optional",
        "Используются переменные HTTP_PROXY, HTTPS_PROXY, ALL_PROXY, NO_PROXY и ручные настройки прокси Windows. PAC и автообнаружение не поддерживаются." => {
            "Uses HTTP_PROXY, HTTPS_PROXY, ALL_PROXY, NO_PROXY, and manual Windows proxy settings. PAC and automatic discovery are not supported."
        }
        "Используются переменные прокси окружения или ручной прокси из GSettings. Нажмите «Применить», чтобы перечитать настройки системы." => {
            "Uses proxy environment variables or the manual proxy from GSettings. Select Apply to reload system settings."
        }
        "Используются переменные прокси окружения или системные настройки прокси macOS. PAC и автообнаружение не поддерживаются." => {
            "Uses proxy environment variables or macOS system proxy settings. PAC and automatic discovery are not supported."
        }
        "Имена сайтов разрешает SOCKS5-прокси." => {
            "The SOCKS5 proxy resolves destination hostnames."
        }
        "Используется текущий пароль. Чтобы заменить его, введите новый." => {
            "The current password is in use. Enter a new one to replace it."
        }
        "Сохранить пароль в системном хранилище" => {
            "Save the password in the system credential store"
        }
        "Без сохранения пароль действует до закрытия приложения." => {
            "An unsaved password is kept until the app closes."
        }
        "Проверить соединение" => "Test connection",
        "Применить" => "Apply",
        "Проверьте параметры в разделе «Подключение»." => {
            "Check your settings in the Connection section."
        }
        "Теги" => "Tags",
        "Подписки" => "Following",
        "Профиль" => "Profile",
        "Закладки" => "Bookmarks",
        "Избранное" => "Favorites",
        "История" => "History",
        "Оффлайн" => "Offline",
        "Назад" => "Back",
        "На главную" => "Home",
        "Проверка сохранённого ключа…" => "Checking saved key…",
        "Проверка хранилища" => "Checking storage",
        "Первый запуск" => "First launch",
        "Хранилище ключа" => "Key storage",
        "Хранилище ключа:" => "Key storage:",
        "системное хранилище (keyring)" => "system storage (keyring)",
        "зашифрованный файл (api-key.age)" => "encrypted file (api-key.age)",
        "не сохраняется (session)" => "not saved (session)",
        "Страница работы" => "Gallery",
        "Ридер" => "Reader",
        "Развернуть панель" => "Expand sidebar",
        "Свернуть панель" => "Collapse sidebar",
        "Продолжить" => "Continue",
        "Стр." => "Page",
        "Страниц" => "pages",
        "Поиск" => "Search",
        "Поиск по названию или тегам" => "Search by title or tags",
        "Галереи не найдены" => "No galleries found",
        "Загрузка…" => "Loading…",
        "Скачивание" => "Downloading",
        "Библиотека" => "Library",
        "Повторить" => "Retry",
        "Тег" => "Tag",
        "По умолчанию" => "Default",
        "По названию" => "By title",
        "По объёму" => "By length",
        "Крупные обложки" => "Large covers",
        "Компактная сетка" => "Compact grid",
        "Отслеживать" => "Follow",
        "Следить" => "Follow",
        "Не следить" => "Unfollow",
        "Отмена" => "Cancel",
        "Сохранить" => "Save",
        "Удалить" => "Delete",
        "Удалить оффлайн-копию" => "Delete offline copy",
        "Убрать из избранного" => "Remove from favorites",
        "Очистить кэш" => "Clear cache",
        "Очистить оффлайн" => "Clear offline copies",
        "Сменить ключ" => "Change key",
        "Выйти" => "Log out",
        "Светлая" => "Light",
        "Тёмная" => "Dark",
        "Сепия" => "Sepia",
        "Полночь" => "Midnight",
        "Сакура" => "Sakura",
        "Матча" => "Matcha",
        "Тема оформления:" => "Theme:",
        "Оттенок страницы в читалке" => "Tint reader pages",
        "Масштаб интерфейса:" => "Interface scale:",
        "Анимации интерфейса:" => "Interface animations:",
        "Плавные переходы между экранами и в боковой панели" => {
            "Smooth transitions between screens and in the sidebar"
        }
        "Язык интерфейса:" => "Interface language:",
        "Системный" => "System",
        "Фильтры каталога:" => "Catalog filters:",
        "Язык и исключённые теги применяются ко всем спискам; сортировка — к поиску и спискам по тегу." => {
            "Language and excluded tags apply to all lists; sorting applies to searches and tag lists."
        }
        "Количество страниц · очистите поле, чтобы снять ограничение" => {
            "Page count · clear the field to remove the limit"
        }
        "Введите целое неотрицательное число страниц." => {
            "Enter a non-negative whole number of pages."
        }
        "Сохранить фильтры" => "Save filters",
        "Экспорт CBZ" => "CBZ export",
        "Выбрать папку…" => "Choose folder…",
        "Папка не выбрана" => "No folder selected",
        "Больше не спрашивать, куда сохранять" => {
            "Do not ask where to save again"
        }
        "Хранилище" => "Storage",
        "Очистка…" => "Cleaning…",
        "Очистка доступна после завершения операций с файлами." => {
            "Cleaning is available after file operations finish."
        }
        "Не удалось сохранить настройки." => "Could not save settings.",
        "✓ Настройки сохранены" => "✓ Settings saved",
        "API-ключ" => "API key",
        "Введите API-ключ для входа" => "Enter an API key to sign in",
        "Проверка…" => "Checking…",
        "Проверить и сохранить" => "Validate and save",
        "Ключ сохранён" => "Key saved",
        "Сервис не принял ключ. Проверьте ключ и права доступа." => {
            "The service rejected the key. Check the key and permissions."
        }
        "Сеть недоступна. Ключ не сохранён." => {
            "The network is unavailable. The key was not saved."
        }
        "Системное хранилище недоступно. Выберите вариант хранения." => {
            "System password storage is unavailable. Choose a storage option."
        }
        "Хранилище недоступно" => "Storage unavailable",
        "Нет доступа к диспетчеру учётных данных Windows. Повторите попытку." => {
            "Could not access Windows Credential Manager. Try again."
        }
        "Нет доступа к связке ключей macOS. Повторите попытку." => {
            "Could not access the macOS Keychain. Try again."
        }
        "Зашифрованный файл с паролем" => "Encrypted file with a password",
        "Не сохранять" => "Do not save",
        "О приложении" => "About",
        "Проверить обновления" => "Check for updates",
        "Перейти на версию с поддержкой local-web" => {
            "Switch to a version with local-web support"
        }
        "Установить версию с поддержкой local-web" => {
            "Install the version with local-web support"
        }
        "В последнем релизе нет подходящей сборки с поддержкой local-web." => {
            "The latest release has no compatible build with local-web support."
        }
        "Открыть релиз (файлы local-web)" => "Open release (local-web files)",
        "Проверяем…" => "Checking…",
        "Открыть релиз" => "Open release",
        "Установить обновление" => "Install update",
        "Загрузка и установка…" => "Downloading and installing…",
        "Обновлений нет." => "No updates available.",
        "Комментарии" => "Comments",
        "Написать комментарий" => "Write a comment",
        "Закрыть профиль" => "Close profile",
        "Комментариев нет." => "No comments.",
        "Читать" => "Read",
        "Страниц нет" => "No pages",
        "Скачать для оффлайн" => "Download for offline use",
        "Сохранить CBZ" => "Save CBZ",
        "Сохранить CBZ (повтор)" => "Save CBZ (retry)",
        "Режим: прокрутка" => "Mode: scrolling",
        "Режим чтения" => "Reading focus",
        "Выйти из режима чтения" => "Exit reading focus",
        "Режим: постранично" => "Mode: single page",
        "У галереи нет доступных страниц." => {
            "This gallery has no available pages."
        }
        "Далее ›" => "Next ›",
        "‹ Назад" => "‹ Back",
        "По алфавиту" => "Alphabetical",
        "По популярности" => "By popularity",
        "Совпадений нет. Проверьте начало имени и вкладку." => {
            "No matches. Check the name prefix and tab."
        }
        "Автор" => "Artist",
        "Группа" => "Group",
        "Теги:" => "Tags:",
        "Страницы:" => "Pages:",
        "Сохранено" => "Saved",
        "Выбрать хранилище" => "Choose storage",
        "Не удалось открыть выбор папки." => {
            "Could not open the folder picker."
        }
        "Не удалось обновить закладки" => "Could not refresh bookmarks",
        "Ошибка удаления" => "Delete error",
        "Импорт JSON" => "Import JSON",
        "Экспорт JSON" => "Export JSON",
        "Обновить" => "Refresh",
        "Не указано" => "Not specified",
        "Загрузка профиля…" => "Loading profile…",
        "Профиль на nhentai" => "Profile on nhentai",
        "Изменить профиль на nhentai" => "Edit profile on nhentai",
        "Начало имени · до 50 совпадений" => {
            "Name prefix · up to 50 matches"
        }
        "Куда сохранить работу?" => "Where should the archive be saved?",
        "Архив уже существует. Заменить его?" => {
            "The archive already exists. Replace it?"
        }
        "Заменить" => "Replace",
        "Повторить скачивание" => "Retry download",
        "Забыл пароль" => "Forgot password",
        "Повторите парольную фразу" => "Repeat the passphrase",
        "Парольные фразы не совпадают" => "Passphrases do not match",
        "Защита файла целиком зависит от стойкости вашего пароля. Восстановить фразу нельзя." => {
            "The file's protection depends entirely on the strength of your password. The passphrase cannot be recovered."
        }
        "Не найдено системное хранилище паролей. Запустите gnome-keyring или KWallet либо выберите другой вариант." => {
            "System password storage was not found. Start gnome-keyring or KWallet, or choose another option."
        }
        "Проверяю…" => "Checking…",
        "Проверить" => "Check",
        "Работ:" => "Works:",
        "Подписка сохранена" => "Subscription saved",
        "Подписка удалена" => "Subscription removed",
        "Не удалось изменить подписку" => "Could not change subscription",
        "← Назад" => "← Back",
        "nh-rs — Первый запуск" => "nh-rs — First launch",
        "Ключ не принят сервисом. Введите API-ключ заново." => {
            "The service rejected the key. Enter your API key again."
        }
        "Введите новый API-ключ." => "Enter a new API key.",
        "Удаление сохранённого ключа…" => "Removing the saved key…",
        "Не удалось удалить API-ключ. Восстановите доступ к хранилищу и повторите попытку." => {
            "Could not remove the API key. Restore access to the credential store and try again."
        }
        "Вы вышли. Введите API-ключ заново." => {
            "You are signed out. Enter your API key to sign in again."
        }
        "Файл ключа удалён. Введите API-ключ заново." => {
            "The key file was deleted. Enter your API key again."
        }
        "Сеть недоступна. Проверьте подключение и повторите попытку." => {
            "Could not connect. Check your connection and try again."
        }
        "Неверный ключ или недостаточно прав." => {
            "Invalid API key or insufficient permissions."
        }
        "Превышен лимит запросов. Повторите позже." => {
            "Rate limit reached. Try again later."
        }
        "Неожиданный формат ответа сервиса." => {
            "Unexpected response format from the service."
        }
        "В закладки" => "Add to bookmarks",
        "Каталог · фильтры" => "Catalog · filters",
        "Авторы" => "Artists",
        "Группы" => "Groups",
        "Пародии" => "Parodies",
        "Персонажи" => "Characters",
        "Категории" => "Categories",
        "Языки" => "Languages",
        "Автор:" => "Artist:",
        "Авторы:" => "Artists:",
        "Загрузка работы" => "Loading gallery",
        "Ошибка загрузки работы" => "Could not load gallery",
        "Загрузка страницы…" => "Loading page…",
        "Подержите ЛКМ ещё немного…" => {
            "Keep holding the left mouse button…"
        }
        "дата не указана" => "date unavailable",
        "В локальных закладках" => "In local bookmarks",
        "В локальные закладки" => "Add to local bookmarks",
        "Уменьшить превью страниц" => "Smaller page previews",
        "Увеличить превью страниц" => "Larger page previews",
        "Не удалось сохранить все страницы. Проверьте соединение и свободное место." => {
            "Could not save all pages. Check your connection and available disk space."
        }
        "Не удалось удалить оффлайн-копию." => {
            "Could not delete the offline copy."
        }
        "Избранное nhentai" => "nhentai favorites",
        "Избранное nhentai: загрузка…" => "Loading nhentai favorite status…",
        "Убрать из избранного nhentai" => "Remove from nhentai favorites",
        "В избранное nhentai" => "Add to nhentai favorites",
        "Проверить избранное nhentai" => "Check nhentai favorite status",
        "Показать комментарии" => "Show comments",
        "Обновить профиль" => "Refresh profile",
        "В настройках nhentai можно загрузить аватар, изменить имя, описание и любимые теги, а также сменить пароль. После сохранения нажмите «Обновить профиль»." => {
            "In your nhentai settings, you can upload an avatar, edit your name, bio, and favorite tags, or change your password. After saving, select ‘Refresh profile’."
        }
        "RTL: вкл" => "RTL: on",
        "RTL: выкл" => "RTL: off",
        "Следующая страница" => "Next page",
        "Предыдущая страница" => "Previous page",
        "Локальный файл недоступен. Удалите копию и скачайте работу заново." => {
            "The local file is unavailable. Delete the offline copy and download the gallery again."
        }
        "Не удалось загрузить страницу: проверьте соединение" => {
            "Could not load the page. Check your connection."
        }
        "Страница не найдена на сервере" => {
            "Page not found on the server"
        }
        "Сервер отклонил запрос страницы" => {
            "The server rejected the page request"
        }
        "Изображение превышает допустимый размер." => {
            "The image exceeds the size limit."
        }
        "Не удалось обработать изображение страницы" => {
            "Could not process the page image"
        }
        "Здесь появятся работы, скачанные кнопкой «Скачать для оффлайн»." => {
            "Galleries downloaded with ‘Download for offline use’ will appear here."
        }
        "Нажмите сердечко на обложке, чтобы добавить работу в закладки." => {
            "Select the heart on a cover to bookmark the gallery."
        }
        "Войдите с API-ключом, чтобы открыть избранное nhentai." => {
            "Sign in with an API key to view your nhentai favorites."
        }
        "Не удалось загрузить список." => "Could not load the list.",
        "Избранное nhentai пока пусто." => "You have no nhentai favorites yet.",
        "История чтения пуста. Откройте галерею, чтобы она появилась здесь." => {
            "Your reading history is empty. Open a gallery to add it to your history."
        }
        "Выбрать папку для экспорта закладок" => {
            "Choose a folder to export bookmarks"
        }
        "Выбрать JSON закладок" => "Choose a bookmarks JSON file",
        "Не удалось сохранить отметку о просмотре" => {
            "Could not mark the subscription as viewed"
        }
        "Не удалось записать подписки" => "Could not save subscriptions",
        "Не удалось удалить подписку" => {
            "Could not remove the subscription"
        }
        "Выбрать папку для экспорта подписок" => {
            "Choose a folder to export subscriptions"
        }
        "Подписки экспортированы" => "Subscriptions exported",
        "Не выбрана папка" => "No folder selected",
        "Не удалось экспортировать подписки" => {
            "Could not export subscriptions"
        }
        "Выбрать JSON подписок" => "Choose a subscriptions JSON file",
        "Не удалось импортировать JSON подписок" => {
            "Could not import the subscriptions JSON file"
        }
        "Проверка использует фильтры на момент подписки." => {
            "Checks use the filters that were active when you followed each tag."
        }
        "Пока нет подписок. На экране «Теги» (вкладки «Авторы» и «Группы») отметьте теги кнопкой «Следить»." => {
            "You aren’t following anyone yet. In Tags, open Artists or Groups and select ‘Follow’."
        }
        "Нужна проверка" => "Not checked yet",
        "Предыдущая страница подписок" => {
            "Previous page of subscriptions"
        }
        "Следующая страница подписок" => "Next page of subscriptions",
        "Не удалось сохранить сортировку" => {
            "Could not save the sort order"
        }
        "Выберите папку для архива" => "Choose a folder for the archive",
        "Выбрать папку для CBZ" => "Choose a folder for CBZ files",
        "Каталог загрузок недоступен" => {
            "The downloads folder is unavailable"
        }
        "Не удалось сохранить архив" => "Could not save the archive",
        "Не удалось скачать страницы. Архив не сохранён." => {
            "Could not download the pages. The archive was not saved."
        }
        "архив.cbz" => "archive.cbz",
        "Удалить оффлайн-копию?" => "Delete the offline copy?",
        "Удалить все оффлайн-копии?" => "Delete all offline copies?",
        "Очистить кэш приложения?" => "Clear the app cache?",
        "Временные изображения будут удалены из памяти и с диска. Скачанные работы останутся доступны." => {
            "Temporary images will be removed from memory and disk. Downloaded galleries will still be available."
        }
        "Очистить" => "Clear",
        "Оффлайн-копии удалены" => "Offline copies deleted",
        "Не удалось удалить все оффлайн-копии. Повторите очистку." => {
            "Could not delete all offline copies. Try again."
        }
        "Кэш очищен" => "Cache cleared",
        "Не удалось полностью очистить кэш." => {
            "Could not clear the entire cache."
        }
        "Язык, например english" => "Language, e.g. english",
        "Исключённые теги через запятую, например tag-1, group-2" => {
            "Excluded tags, separated by commas, e.g. tag-1, group-2"
        }
        "Сортировка, например popular или date" => {
            "Sort order, e.g. popular or date"
        }
        "Любое число" => "Any number",
        "Публичный релиз на GitHub не найден." => {
            "No public release was found on GitHub."
        }
        "Достигнут лимит запросов GitHub. Повторите позже." => {
            "GitHub rate limit reached. Try again later."
        }
        "Не удалось определить версию релиза на GitHub." => {
            "Could not determine the release version on GitHub."
        }
        "Не удалось связаться с GitHub. Повторите проверку позже." => {
            "Could not reach GitHub. Check for updates again later."
        }
        "Обновление установлено. Закройте и снова запустите nh-rs." => {
            "Update installed. Restart nh-rs to use the new version."
        }
        "Не удалось установить обновление." => {
            "Could not install the update."
        }
        "Неофициальный клиент nhentai для поиска и чтения манги на Linux и Windows." => {
            "An unofficial nhentai client for finding and reading manga on Linux and Windows."
        }
        "Не найден каталог установки." => {
            "Could not find the installation folder."
        }
        "Нет доступа к каталогу установки." => {
            "Could not access the installation folder."
        }
        "Не удалось загрузить файл обновления." => {
            "Could not download the update file."
        }
        "GitHub не выдал файл обновления." => {
            "GitHub did not return the update file."
        }
        "Загрузка прервалась." => "The download was interrupted.",
        "Размер файла не совпадает с размером в релизе." => {
            "The file size does not match the size listed in the release."
        }
        "Не удалось записать файл обновления." => {
            "Could not write the update file."
        }
        "Некорректный ZIP-архив." => "Invalid ZIP archive.",
        "В ZIP нет исполняемого файла nh-rs." => {
            "The ZIP archive does not contain the nh-rs executable."
        }
        "Некорректный исполняемый файл в ZIP." => {
            "The executable in the ZIP archive is invalid."
        }
        "Неверный размер исполняемого файла в ZIP." => {
            "The executable in the ZIP archive has an unexpected size."
        }
        "Проверка SHA-256 или размера файла не пройдена." => {
            "The file failed the SHA-256 or size check."
        }
        "Формат исполняемого файла не совпадает с форматом установки." => {
            "The executable format does not match this installation."
        }
        "В этом каталоге уже устанавливается обновление." => {
            "An update is already being installed in this folder."
        }
        "Файл установки изменился. Проверьте обновления заново." => {
            "The installed file has changed. Check for updates again."
        }
        "Не удалось заменить файл установки." => {
            "Could not replace the installed file."
        }
        "Предыдущее обновление ещё не завершено. Перезапустите приложение." => {
            "The previous update is still pending. Restart the app."
        }
        _ => return None,
    })
}

fn system_language_from_locale(locale: &str) -> LanguageSetting {
    if locale
        .split(['-', '_', '.', '@'])
        .next()
        .is_some_and(|language| language.eq_ignore_ascii_case("ru"))
    {
        LanguageSetting::Russian
    } else {
        LanguageSetting::English
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_contains_english_translations() {
        assert_eq!(english("Настройки"), Some("Settings"));
        assert_eq!(english("Локальный доступ"), Some("Local access"));
        assert_eq!(
            english("Выбрать папку для CBZ"),
            Some("Choose a folder for CBZ files")
        );
        assert_eq!(
            english("Страница не найдена на сервере"),
            Some("Page not found on the server")
        );
    }

    #[test]
    fn unsupported_system_locale_falls_back_to_english() {
        assert_eq!(
            system_language_from_locale("fr_FR.UTF-8"),
            LanguageSetting::English
        );
        assert_eq!(
            system_language_from_locale("ru_RU.UTF-8"),
            LanguageSetting::Russian
        );
        assert_eq!(
            system_language_from_locale("ru@variant"),
            LanguageSetting::Russian
        );
    }
}
