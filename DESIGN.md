# Rave-Rust desktop · v0.4 visual replacement
Mode: **Operate**, code-led. Pinned by the user: the product should feel like the real Rave and previous v0.3 was rejected as generic AI slop. References: actual desktop watch screenshot (Make Tech Easier, July 2023), desktop dark room (Dispcam), actual Rave lobby (Clubic), official FAQ. No imitation of proprietary logo, images, providers or fictitious public sessions.

## Critique of v0.3 (real captures)
- P1: the large marketing heading, hero card, decorative play circles and generous empty gradient made a two-action consumer app look like a landing-page template instead of Rave.
- P1: every interactive and noninteractive block had the same round border, lowering hierarchy and making the interface busy. The control bar looked like styled form buttons, not video controls.
- P1: the player was inside a padded box and had unnecessary chrome; reference uses the video itself as the surface and adjacent chat.
- P2: the room sidebar used oversized avatar badges, duplicated participant description, and unnecessary empty-state illustration. Reference is a compact running conversation with contextual privacy/invitation.
- P2: too much generic blue-violet throughout; actual desktop reference uses black, charcoal, restrained white controls, and subtle content-driven/atmospheric color. The deliberate accent should be only the active state.
- P2: no persistent public directory or actual YouTube integration, so visual density cannot be created with fake sessions. Honest local video rows and progressive invitation are real; don't pretend.

## Direction contract
- **THESIS:** a quiet shared video surface. For someone watching a film late on a laptop, the app recedes until they need a room control.
- **OWN-WORLD:** nearly black player (#08090c), charcoal sidebar (#16191f), honest one-pixel dividers, warm-white text, muted neutral secondary text, tiny cool active accent. Segoe UI 13/14/16px; one 20px wordmark. Native owner-drawn buttons and line icons, white round play control; flat navigational affordances. No large cards, gradients on every surface, fake activity or decorative hero.
- **STORY:** open → choose local video or join → select/paste → room playback leads; chat and invite always visible. Recents are selected real files, not public rooms. Connection error is a readable state, not a technical field.
- **FIRST VIEWPORT:** a 50px top bar, compact content rows left and slim source list right; room uses the canvas almost edge-to-edge on left and a 300–340px conversation on right, minimal title/seek/time/controls on a black strip. The content carries the color.
- **FORM:** seed: none (pinned), “1 в 1 рейв”, adjusted for independent identity and actual shipped features. Signature: viewing canvas seamlessly shares a compact, persistent conversation, not a dashboard panel.
- **FINISH:** "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance". This is a native GDI+ project; there is no web detector. Assets are original, locally generated samples only.

## Измеримое сравнение / проверка
[Полный референс lobby](https://pic.clubic.com/9b5ff0872111613/1200x629/smart/comment-utiliser-rave-watch-together-2.png): верхняя полоса 62px из 524, поиск 45px, правая колонка ~15%, две колонки капсул с фото. v0.4 при 1120x650: 63px верх, 44px поиск, 15% источники, две колонки капсул с действующими действиями. [Полный референс просмотра](https://www.dispcam.com/img/blog/rave-share.jpg): чёрная область проигрывателя слева 69%, правая 31%; верхний ряд и минимальные элементы управления. v0.4: те же пропорции, видео без внутренней рамки и белые нативные контролы, invite/privacy рядом с чатом. Содержимое закрытых каталогов, фирменные логотипы, платные платформы и публичные комнаты не копировались.
Открыты снимки живых lobby/create/watch при 1120×650 до последних мелких правок, затем повторный захват. Пользователь оценил v0.4 как более приемлемую базу, не как окончательное равенство оригиналу. Расширенный GUI-тест и TLS E2E прошли. Сохраняем визуальную базу, продолжаем функциональные этапы.

## v0.8 — уточнение существующего Operate UI, не смена визуального мира

Три независимых UX-ревью выявили: ложное пустое состояние про активные комнаты, action-card среди видео, фиксированный пустой ряд, лишние поля перед выбором типа приглашения, дублирующийся статус, фиксированные 64 px у длинного чата, сброс прокрутки при новом сообщении и ложный успех clipboard. Сохранены цветовое поле лобби, геометрия 63/44, узкий rail, стиль капсул и почти чёрный canvas с conversation справа. Знакомая композиция Rave-reference остаётся ориентиром, собственные иконки, честные фактические данные.

- HOME layout — одна функция для отображения/раскладки отфильтрованных настоящих видео. Действительно открытый recent первым (в памяти сеанса), демо вторым. Единственное совпадение занимает первый слот; следующий блок следует за последним рядом. Rail 150–200 px, при узкой основной области одна колонка. Нет списка якобы доступных комнат или неработающих источников; ясное «Есть приглашение?» и действие.
- JOIN — фокус на ссылке. Чистая классификация без запросов: Rave-Rust раскрывает имя и то же видео; rave.watch только явно открывается отдельно в Rave или браузере; неверный ввод не передаётся ни плееру, ни системе. Черновик сохраняется при Back. Никакого представления handoff как нативного входа.
- ROOM — одна строка имени медиа и статуса, связанная точка/подпись. В боковой панели — одна приватность, Пригласить, Чат/Участники с реальными данными. Неизменяемые ID сообщений обеспечивают anchor при новом сообщении, measured rows для переносов; wheel управляет только viewport sidebar. При чтении старых сообщений видна кнопка новых, вкладка участников имеет собственную позицию. Черновик чата переживает transient reconnect. UI не рисует весь чат при перерисовке каждой кнопки.
- Фокус — контрастный 2 px для edit/controls, accessible native имена Back/Fwd/Send, Enter отправляет текст только при активном чате. Clipboard подтверждается после успешного SetClipboardData, ошибку можно повторить. Плейбек/собственный wire v5 сохранены.

Проверка по Impeccable/Craft Floor: запускаем Native UI и проверяем реальный PNG при 1120×650 и минимальном 730×520, разные join modes и длинное сообщение. Дизайн не объявляется равным закрытому оригиналу; высокие DPI/скринридеры и физические дополнительные мониторы требуют отдельной проверки.


## v0.9 — выразительность без фоновой нагрузки и геометрическая корректность видео

Повторное ревью по Impeccable Animate/Optimize/Polish с реальными v0.8 PNG сравнило layout с публичным desktop Rave. Скопированными бренд-ассетами, внешними каталогами или фиктивными комнатами плотность не создаём. В лобби умеренное тёплое поле слева и кобальтово-фиолетовое справа; rail повторяет геометрический принцип Create + действующие способы выбора, а не неработающие провайдеры. Контрастный поиск, отдельный clear, компактный заголовок и независимые векторные пиктограммы. Демо честно подписано, recent означает успешно открытый локальный файл в этом запуске; URL и его query не сохраняются как recent. Drop служит только подготовке формы, не запускает сеть/медиа, ограничен одним локальным допустимым файлом.

- **Motion**: 110 мс вход hover / 90 выход, 70 press / 100 release, фиксированная геометрия hitbox, плавное easing, максимум ~30 обновлений/сек только при переходе. Одно event-driven WM_TIMER останавливается при завершении, инвалидируются изменяемые controls, старый hover сбрасывается при быстром переходе. При reduced motion/high contrast — немедленные состояния; focus мгновенный. Настройки Windows не меняются. Отдельные hover captures подтверждают промежуточное и конечное состояние.
- **Canvas**: Media Foundation GetNativeVideoSize сообщает визуальное соотношение сторон; черный viewport, фактический video HWND всегда вписан пропорционально, метаданные обновляют layout при изменении, UpdateVideoStream получает собственную полную client область. Нет анимации resize decoder HWND. Проверено 16:9, portrait, wide, fullscreen и изменение ширины чатом. Графический результат QA с круглой луной: исходник 148×148, v0.8 88×107 при 1120, v0.9 89×89.
- **Room**: настоящее скрытие sidebar с сохранением чата/вкладки, доступные роли и privacy, одна строка приглашения/вкладок. Seek имеет увеличенный hitbox, tooltip от фактической duration, команда только после release; отдельная локальная громкость Media Foundation не влияет на гостей. Пауза сохраняет кадр. Ошибки связи и reconnect не скрываются очередью чата. Компактный chat остаётся DOM-независимым Native Win32.
- **Finish**: визуально осмотрены собственные захваты реальных windows 1120×650, 730×520, 1440×884 (запрошено 1440×900, ограничено рабочей областью), устранена обрезанная дублирующая строка участников. Снимки из PrintWindow своего HWND, не запись чужого рабочего стола. Нет заявления, что закрытые эффекты оригинала воспроизведены пиксельно. Нет постоянного blur/Chromium/анимации ради эффекта. Высокий DPI, narrator, многочасовой playback и физический второй хост остаются отдельным тестом.


## v0.10 — polished material, не новый layout

Сохраняем понятную геометрию v0.9, реальную работу поиска, собственных комнат и медиаплеера. Широкое ревью пяти дизайнеров предложило единое, более сдержанное тёмное стекло вместо плоской яркой полосы и однообразной заливки; не строим другой экран и не обещаем пиксельный клон. Реализованы компактные скругления, дымчатый inset search с одной заливкой native EDIT/родительского поля, настоящий локальный thumbnail с отступами, 2-stop clipped gradient на карточках, тонкие specular кромки и subdued warm/cobalt фон. Источники только действующие, no fake feed. Без копирования бренда/закрытых ассетов.

- Плеер остаётся доминирующей поверхностью, отрисовка Media Foundation и aspect-fit HWND сохранены. Transport bar отдельно от видео; локальная кромка, компактные кнопки, тёмный composer с native EDIT. Вкладки плоские, выбранная подчеркивается отдельно; toggle скрытия чата — отдельная pill с собственной пиктограммой. Чат непрозрачен. Никакого размытия видео или захвата чужого рабочего стола.
- Согласованная палитра semantic Windows colors при high contrast: Window/WindowText, ButtonFace/ButtonText, Highlight/HighlightText; в нормальном режиме холодно-дымчатые поверхности и умеренные gradients. Высокий contrast не включает motion даже в override. Один внешний focus ring у полей, dark ring на светлом CTA и локальный lavender на тёмных controls. Focus рисуется последним и по форме поверхности; Tab/Shift+Tab следуют видимым полям и пропускают hidden/disabled.
- Локализованные нативные tooltip с динамической подписью play/mute, время на seek по фактической duration; очищаются при minimize/deactivation/screen transition. Один event-driven motion timer, без постоянной фоновой анимации. Никакого системного acrylic, вычисления blur или WebView.
- `rave.watch` — только кандидат явного OS handoff. Служебные маршруты, указанные в опубликованном Apple association, и стандартная metadata directory исключены; действительная комната определяется не нашим приложением. Никаких сетевых probes. Syncer не объявляет успешным отклонённый decoder rate; читает реальную установленную скорость и сохраняет прежний debounce.

Референс используется для композиции, а не копирования логотипа, закрытых ресурсов или оригинальной сетевой реализации. Проверяем только живые native captures, keyboard order, reduced motion, локально форсированный semantic branch high contrast (не изменение ОС), E2E, память и CPU. Реальная системная HC-тема, 125/150% DPI и accessibility screen reader отдельно требуют тестов.


## v0.11
Визуальный дизайн v0.10 сохранён. Улучшения относятся к синхронизации и тестированию, а не новому декоративному интерфейсу: actual rate readback, ограниченная адаптация seek landing, monotonic revision и собственный benchmark только по opt-in cargo feature. Normal release не запускает измерительные процессы, не использует WebView или внешние сервисы.


## v0.12
Визуальный layout прежний. Ведущий видит актуальное намерение Play/Pause вместо запаздывающего decoder flag. При отсутствии свежего snapshot управление недоступно; viewer остаётся viewer, mute/fullscreen локальны. Быстрые повторные кнопки обрабатываются последовательно через собственный authoritative backend.
