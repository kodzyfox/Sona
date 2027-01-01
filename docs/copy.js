export const copy = {
  ru: {
    title: 'Sona — Диктовка для macOS, Windows и Linux',
    language: 'Язык сайта',
    menu: 'Меню',
    features: 'Возможности',
    how: 'Как это работает',
    faq: 'Вопросы',
    headline: 'Пишите голосом',
    lead: 'Sona превращает речь в текст прямо в ваших приложениях. Диктуйте без интернета и регистрации.',
    mac: 'Скачать для macOS',
    windows: 'Скачать для Windows',
    demo: 'Смотреть демо',
    reset: 'Сбросить анимацию',
    stop: 'Приостановить анимацию',
    resume: 'Продолжить анимацию',
    close: 'Закрыть',
    zoom: 'Увеличить снимок',
    inside: 'Внутри Sona',
    tour: [
      [
        'Диктовка и история',
        'Следите за текстом во время записи. В истории можно найти фразу, отредактировать её, скопировать и сравнить с исходным вариантом.',
      ],
      [
        'Личный словарь',
        'Задайте написание имён, брендов и терминов. Например, Sona заменит «гит хаб» на GitHub. Можно добавить до 200 правил и привязать их к языкам.',
      ],
      [
        'Статистика',
        'Посмотрите, сколько слов вы надиктовали за неделю или месяц. Укажите свою скорость печати, чтобы оценить экономию времени.',
      ],
      [
        'Десять палитр',
        'Выберите цвета окна и мини-панели. Её волна реагирует на голос. Сияние и звуки начала и конца записи можно отключить.',
      ],
    ],
    step1: 'Поставьте курсор',
    info1:
      'Откройте письмо, заметку или чат. Нажмите и удерживайте Fn на Mac или Ctrl + Shift + Пробел в Windows.',
    step2: 'Произнесите фразу',
    info2:
      'Sona обрабатывает речь на компьютере. Можно включить удаление запинок и начинать абзацы голосом.',
    step3: 'Отпустите клавишу',
    info3:
      'Sona вставит текст в активное поле. Если вставка недоступна, текст останется в буфере обмена.',
    phrase: 'Встретимся завтра в десять у метро.',
    repeat: 'Повторить пример',
    space: 'Пробел',
    faqTitle: 'Частые вопросы',
    questions: [
      [
        'Сколько стоит Sona?',
        'Sona бесплатна. Исходный код доступен на GitHub по лицензии GPL-3.0 или более поздней версии. Аккаунт и подписка не нужны.',
      ],
      [
        'Куда отправляется моя речь?',
        'TinyASR распознаёт речь на вашем устройстве. Аудио обрабатывается в памяти и не сохраняется. По умолчанию тексты хранятся локально в незашифрованной базе SQLite. Историю можно отключить, а прежние записи удалить. Интернет нужен для загрузки языковых пакетов и обновлений.',
      ],
      [
        'Какие языки поддерживаются?',
        'Интерфейс приложения доступен на русском и английском. Для диктовки встроены русский, английский и украинский. В каталоге 38 пакетов, включая встроенный. Французский, испанский и немецкий можно скачать в настройках. Есть автоопределение языка и переключение после паузы.',
      ],
      [
        'Можно ли расшифровать аудиофайл?',
        'Да. В разделе «Диктовка» выберите «Аудиофайл». Максимум 10 минут и 64 МБ. Попробуйте WAV или MP3. Доступные форматы зависят от системы. Текст появится в Sona.',
      ],
      [
        'Как настроить клавиши и вставку?',
        'В настройках выберите сочетание и режим удержания или повторного нажатия. На Mac для фоновой работы Fn и вставки могут понадобиться разрешения в настройках конфиденциальности. Если Fn недоступна, попробуйте Ctrl + Shift + Пробел.',
      ],
      [
        'Как запускать Sona в фоне?',
        'Закройте окно. Sona останется в строке меню Mac или системном трее Windows. Там можно открыть её снова или полностью выйти. Автозапуск включается в настройках.',
      ],
      [
        'Какие сборки доступны?',
        'Версия 1.2.0 доступна для macOS на Apple Silicon и Windows x64. Установщик Windows не подписан Authenticode, сборка Mac не заверена Apple. Система может показать предупреждение. Для Linux x64 доступны .deb и AppImage (бета). В Wayland используется ручная вставка.',
      ],
    ],
    get: 'Скачать Sona',
    builds: 'Версия 1.2.0 · macOS Apple Silicon и Windows x64 · Linux x64 (Beta)',
    releases: 'Все релизы',
    issues: 'Сообщить об ошибке',
  },
  en: {
    title: 'Sona — Offline dictation for macOS, Windows and Linux',
    language: 'Website language',
    menu: 'Menu',
    features: 'Features',
    how: 'How it works',
    faq: 'FAQ',
    headline: 'Write with your voice',
    lead: 'Sona turns speech into text right inside your apps. Dictate offline without an account.',
    mac: 'Download for macOS',
    windows: 'Download for Windows',
    demo: 'Watch demo',
    reset: 'Reset animation',
    stop: 'Pause animation',
    resume: 'Resume animation',
    close: 'Close',
    zoom: 'Enlarge screenshot',
    inside: 'Inside Sona',
    tour: [
      [
        'Dictation and history',
        'Watch the text appear as you speak. Search your history, edit a transcript, copy it or compare it with the original.',
      ],
      [
        'Personal dictionary',
        'Set the spelling of names, brands and technical terms. Turn “git hub” into GitHub with up to 200 rules that can be specific to a language.',
      ],
      [
        'Statistics',
        'Review your word count over 7 or 30 days. Enter your typing speed to estimate how much time you saved.',
      ],
      [
        'Ten color palettes',
        'Choose colors for the window and the small recording panel. The waveform follows your voice. Turn off the glow or recording sounds whenever you like.',
      ],
    ],
    step1: 'Place your cursor',
    info1: 'Open an email, note or chat. Hold Fn on Mac or Ctrl + Shift + Space on Windows.',
    step2: 'Say what you want to write',
    info2:
      'Sona processes speech on your computer. You can enable filler removal and start new paragraphs by voice.',
    step3: 'Release the shortcut',
    info3:
      'Sona inserts the text into the active field. If insertion is unavailable, the text stays on your clipboard.',
    phrase: 'Let’s meet at the station tomorrow at ten.',
    repeat: 'Replay example',
    space: 'Space',
    faqTitle: 'Common questions',
    questions: [
      [
        'How much does Sona cost?',
        'Sona is free. The source code is available on GitHub under GPL-3.0 or later. No account or subscription is required.',
      ],
      [
        'Where does my voice go?',
        'TinyASR recognizes speech on your device. Audio stays in memory and is never saved. By default, text history is stored locally in an unencrypted SQLite database. You can turn history off and delete previous entries. Language downloads and update checks use the internet.',
      ],
      [
        'Which languages are supported?',
        'The app interface is available in English and Russian. English, Russian and Ukrainian dictation come built in. There are 38 language packs including the built-in pack. Download French, Spanish, German and more in Settings. Sona can detect the language or switch after a pause.',
      ],
      [
        'Can I transcribe an audio file?',
        'Yes. Choose Audio file under Dictation. Files can be up to 10 minutes and 64 MB. Try WAV or MP3. Supported formats depend on your system. The transcript opens in Sona.',
      ],
      [
        'Can I change the shortcut and insertion settings?',
        'Choose a shortcut and hold or toggle mode in Settings. On Mac, background Fn and automatic insertion may need permission in Privacy & Security. Try Ctrl + Shift + Space if Fn is unavailable.',
      ],
      [
        'How do I keep Sona running in the background?',
        'Close the window. Sona stays in the Mac menu bar or Windows system tray. Reopen or quit from there. You can enable launch at login in Settings.',
      ],
      [
        'Which builds are available?',
        'Version 1.2.0 supports Apple Silicon Macs and Windows x64. The Windows installer has no Authenticode signature and the Mac build is not notarized. Your system may show a warning. Linux x64 is available in beta as a .deb or AppImage. Wayland requires manual paste.',
      ],
    ],
    get: 'Download Sona',
    builds: 'Version 1.2.0 · macOS Apple Silicon and Windows x64 · Linux x64 (Beta)',
    releases: 'All releases',
    issues: 'Report an issue',
  },
  fr: {
    title: 'Sona — Dictée hors ligne pour macOS, Windows et Linux',
    language: 'Langue du site',
    menu: 'Menu',
    features: 'Fonctions',
    how: 'Fonctionnement',
    faq: 'FAQ',
    headline: 'Écrivez à la voix',
    lead: 'Sona transforme vos paroles en texte dans vos applications. Dictez hors ligne, sans créer de compte.',
    mac: 'Télécharger pour macOS',
    windows: 'Télécharger pour Windows',
    demo: 'Voir la démo',
    reset: 'Réinitialiser l’animation',
    stop: 'Suspendre l’animation',
    resume: 'Reprendre l’animation',
    close: 'Fermer',
    zoom: 'Agrandir la capture',
    inside: 'Découvrir Sona',
    tour: [
      [
        'Dictée et historique',
        'Suivez le texte pendant la dictée. Retrouvez une phrase, modifiez la transcription, copiez-la ou comparez-la à l’original.',
      ],
      [
        'Dictionnaire personnel',
        'Précisez l’orthographe des noms et des termes techniques. Remplacez « git hub » par GitHub. Ajoutez jusqu’à 200 règles, éventuellement par langue.',
      ],
      [
        'Statistiques',
        'Consultez le nombre de mots dictés sur 7 ou 30 jours. Indiquez votre vitesse de frappe pour estimer le temps gagné.',
      ],
      [
        'Dix palettes de couleurs',
        'Personnalisez la fenêtre et le panneau de dictée. L’onde suit votre voix. Vous pouvez désactiver le halo et les sons d’enregistrement.',
      ],
    ],
    step1: 'Placez le curseur',
    info1:
      'Ouvrez un e-mail, une note ou une discussion. Maintenez Fn sur Mac ou Ctrl + Maj + Espace sur Windows.',
    step2: 'Dictez votre texte',
    info2:
      'Sona traite votre voix sur votre ordinateur. En anglais, russe et ukrainien, vous pouvez supprimer les hésitations et dicter les sauts de paragraphe.',
    step3: 'Relâchez les touches',
    info3:
      'Sona insère le texte dans le champ actif. Si l’insertion est impossible, le texte reste dans le presse-papiers.',
    phrase: 'On se retrouve demain à dix heures à la gare.',
    repeat: 'Revoir l’exemple',
    space: 'Espace',
    faqTitle: 'Questions fréquentes',
    questions: [
      [
        'Combien coûte Sona ?',
        'Sona est gratuite. Le code source est sur GitHub sous licence GPL-3.0 ou ultérieure. Aucun compte ni abonnement requis.',
      ],
      [
        'Où va ma voix ?',
        'TinyASR reconnaît votre voix sur votre appareil. Le son reste en mémoire et n’est pas enregistré sur disque. Par défaut, les textes sont conservés dans une base SQLite locale non chiffrée. Vous pouvez désactiver l’historique et effacer les anciens textes. Internet sert à télécharger les langues et à vérifier les mises à jour.',
      ],
      [
        'Puis-je dicter en français ?',
        'Oui, téléchargez le français dans les paramètres. L’interface de l’application est en anglais et en russe. La dictée en anglais, russe et ukrainien est intégrée. Le catalogue compte 38 packs, dont le pack intégré. Sona peut détecter la langue ou en changer après une pause.',
      ],
      [
        'Puis-je transcrire un fichier audio ?',
        'Oui. Choisissez « Audio file » dans « Dictation ». Limites de 10 minutes et 64 Mo. Essayez un fichier WAV ou MP3. Les formats dépendent du système. La transcription s’affiche dans Sona.',
      ],
      [
        'Comment régler le raccourci et l’insertion ?',
        'Dans les paramètres, choisissez un raccourci à maintenir ou à presser deux fois pour démarrer puis arrêter. Sur Mac, la touche Fn en arrière-plan et l’insertion peuvent nécessiter une autorisation de confidentialité. Si Fn ne répond pas, essayez Ctrl + Maj + Espace.',
      ],
      [
        'Comment garder Sona en arrière-plan ?',
        'Fermez la fenêtre. Sona reste dans la barre des menus sur Mac ou la zone de notification sur Windows. Vous pouvez la rouvrir ou la quitter depuis ce menu et activer le démarrage automatique dans les paramètres.',
      ],
      [
        'Quelles versions sont disponibles ?',
        'La version 1.2.0 prend en charge les Mac Apple Silicon et Windows x64. Le programme Windows n’a pas de signature Authenticode et la version Mac n’est pas notariée par Apple. Un avertissement peut apparaître. La bêta Linux x64 est disponible en .deb et AppImage. Sous Wayland, le collage est manuel.',
      ],
    ],
    get: 'Télécharger Sona',
    builds: 'Version 1.2.0 · macOS Apple Silicon et Windows x64 · Linux x64 (Beta)',
    releases: 'Toutes les versions',
    issues: 'Signaler un problème',
  },
  es: {
    title: 'Sona — Dictado sin conexión para macOS, Windows y Linux',
    language: 'Idioma del sitio',
    menu: 'Menú',
    features: 'Funciones',
    how: 'Cómo funciona',
    faq: 'Preguntas',
    headline: 'Escribe con tu voz',
    lead: 'Sona convierte tu voz en texto en tus aplicaciones. Dicta sin conexión y sin crear una cuenta.',
    mac: 'Descargar para macOS',
    windows: 'Descargar para Windows',
    demo: 'Ver demo',
    reset: 'Reiniciar la animación',
    stop: 'Pausar la animación',
    resume: 'Reanudar la animación',
    close: 'Cerrar',
    zoom: 'Ampliar captura',
    inside: 'Explora Sona',
    tour: [
      [
        'Dictado e historial',
        'Mira cómo aparece el texto mientras hablas. Busca una frase, edita la transcripción, cópiala o compárala con el original.',
      ],
      [
        'Diccionario personal',
        'Elige cómo escribir nombres, marcas y términos técnicos. Convierte «git hub» en GitHub. Puedes añadir hasta 200 reglas y asignarlas a un idioma.',
      ],
      [
        'Estadísticas',
        'Consulta cuántas palabras dictaste en 7 o 30 días. Indica tu velocidad de escritura para estimar el tiempo ahorrado.',
      ],
      [
        'Diez paletas de colores',
        'Personaliza los colores de la ventana y el panel de grabación. La onda sigue tu voz. Puedes desactivar el brillo y los avisos sonoros.',
      ],
    ],
    step1: 'Coloca el cursor',
    info1:
      'Abre un correo, una nota o un chat. Mantén pulsada la tecla Fn en Mac o Ctrl + Mayús + Espacio en Windows.',
    step2: 'Dicta el texto',
    info2:
      'Sona procesa tu voz en el ordenador. En inglés, ruso y ucraniano también puede quitar muletillas y crear párrafos por voz.',
    step3: 'Suelta las teclas',
    info3:
      'Sona inserta el texto en el campo activo. Si no es posible, el texto queda en el portapapeles.',
    phrase: 'Nos vemos mañana a las diez en la estación.',
    repeat: 'Repetir ejemplo',
    space: 'Espacio',
    faqTitle: 'Preguntas frecuentes',
    questions: [
      [
        '¿Cuánto cuesta Sona?',
        'Sona es gratuita. El código está disponible en GitHub bajo la licencia GPL-3.0 o posterior. No necesitas cuenta ni suscripción.',
      ],
      [
        '¿Adónde va mi voz?',
        'TinyASR reconoce tu voz en el dispositivo. El audio se procesa en memoria y no se guarda. Por defecto, el historial de texto se almacena en una base SQLite local sin cifrar. Puedes desactivar el historial y borrar los textos anteriores. La descarga de idiomas y la búsqueda de actualizaciones requieren internet.',
      ],
      [
        '¿Puedo dictar en español?',
        'Sí, descarga el español en los ajustes. La interfaz de la aplicación está en inglés y ruso. El dictado en inglés, ruso y ucraniano viene incluido. El catálogo ofrece 38 paquetes, incluido el inicial. Sona puede detectar el idioma o cambiarlo después de una pausa.',
      ],
      [
        '¿Puedo transcribir un archivo de audio?',
        'Sí. Elige «Audio file» en «Dictation». Se admiten archivos de hasta 10 minutos y 64 MB. Prueba con WAV o MP3. Los formatos dependen del sistema. La transcripción aparece en Sona.',
      ],
      [
        '¿Cómo configuro el atajo y la inserción?',
        'Elige un atajo y decide si quieres mantenerlo pulsado o pulsarlo para iniciar y detener la grabación. En Mac, la tecla Fn en segundo plano y la inserción pueden requerir permisos de privacidad. Si Fn no responde, prueba Ctrl + Mayús + Espacio.',
      ],
      [
        '¿Cómo uso Sona en segundo plano?',
        'Cierra la ventana. Sona permanece en la barra de menús de Mac o en la bandeja del sistema de Windows. Desde ahí puedes abrirla o salir. El inicio automático se activa en los ajustes.',
      ],
      [
        '¿Qué versiones hay disponibles?',
        'La versión 1.2.0 es compatible con Mac con Apple Silicon y Windows x64. El instalador de Windows no tiene firma Authenticode y la versión de Mac no está notarizada por Apple. El sistema puede mostrar una advertencia. La beta para Linux x64 está disponible en .deb y AppImage. En Wayland debes pegar el texto manualmente.',
      ],
    ],
    get: 'Descargar Sona',
    builds: 'Versión 1.2.0 · macOS Apple Silicon y Windows x64 · Linux x64 (Beta)',
    releases: 'Todas las versiones',
    issues: 'Informar de un problema',
  },
  de: {
    title: 'Sona — Offline diktieren für macOS, Windows und Linux',
    language: 'Sprache der Website',
    menu: 'Menü',
    features: 'Funktionen',
    how: 'So geht’s',
    faq: 'Fragen',
    headline: 'Schreib mit deiner Stimme',
    lead: 'Sona wandelt Sprache direkt in deinen Apps in Text um. Diktiere offline und ohne Konto.',
    mac: 'Für macOS laden',
    windows: 'Für Windows laden',
    demo: 'Demo ansehen',
    reset: 'Animation zurücksetzen',
    stop: 'Animation anhalten',
    resume: 'Animation fortsetzen',
    close: 'Schließen',
    zoom: 'Bild vergrößern',
    inside: 'Sona im Überblick',
    tour: [
      [
        'Diktat und Verlauf',
        'Lies beim Sprechen mit. Im Verlauf kannst du nach Text suchen, ihn bearbeiten, kopieren und mit dem Original vergleichen.',
      ],
      [
        'Persönliches Wörterbuch',
        'Lege die Schreibweise von Namen, Marken und Fachbegriffen fest. So wird aus „git hub“ GitHub. Bis zu 200 Regeln lassen sich einzelnen Sprachen zuordnen.',
      ],
      [
        'Statistik',
        'Sieh nach, wie viele Wörter du in 7 oder 30 Tagen diktiert hast. Gib dein Tipp­tempo ein, um die Zeitersparnis zu schätzen.',
      ],
      [
        'Zehn Farbpaletten',
        'Wähle die Farben für das Fenster und die Aufnahmeleiste. Die Welle folgt deiner Stimme. Leuchteffekt und Signaltöne lassen sich ausschalten.',
      ],
    ],
    step1: 'Setze den Cursor',
    info1:
      'Öffne eine E-Mail, eine Notiz oder einen Chat. Halte auf dem Mac Fn gedrückt, unter Windows Strg + Umschalt + Leertaste.',
    step2: 'Diktiere deinen Text',
    info2:
      'Sona verarbeitet Sprache auf deinem Computer. Auf Englisch, Russisch und Ukrainisch kannst du auch Fülllaute entfernen und Absätze per Sprachbefehl einfügen.',
    step3: 'Lass die Tasten los',
    info3:
      'Sona fügt den Text ins aktive Feld ein. Falls das nicht möglich ist, bleibt der Text in der Zwischenablage.',
    phrase: 'Wir treffen uns morgen um zehn am Bahnhof.',
    repeat: 'Beispiel wiederholen',
    space: 'Leertaste',
    faqTitle: 'Häufige Fragen',
    questions: [
      [
        'Was kostet Sona?',
        'Sona ist kostenlos. Der Quellcode steht auf GitHub unter der GPL-3.0 oder einer späteren Version. Du brauchst weder Konto noch Abo.',
      ],
      [
        'Was passiert mit meiner Stimme?',
        'TinyASR erkennt Sprache direkt auf deinem Gerät. Die Audiodaten bleiben im Arbeitsspeicher. Texte werden standardmäßig lokal in einer unverschlüsselten SQLite-Datenbank gespeichert. Du kannst den Verlauf ausschalten und ältere Einträge löschen. Sprachpakete und Updates benötigen Internet.',
      ],
      [
        'Kann ich auf Deutsch diktieren?',
        'Ja, lade Deutsch in den Einstellungen herunter. Die App ist auf Englisch und Russisch bedienbar. Diktieren kannst du sofort auf Englisch, Russisch und Ukrainisch. Der Katalog enthält insgesamt 38 Sprachpakete. Sona kann die Sprache erkennen und nach einer Pause wechseln.',
      ],
      [
        'Kann ich eine Audiodatei transkribieren?',
        'Ja. Wähle unter „Dictation“ den Eintrag „Audio file“. Die Datei darf höchstens 10 Minuten lang und 64 MB groß sein. Probiere WAV oder MP3. Die Formate hängen vom System ab. Der Text erscheint in Sona.',
      ],
      [
        'Wie richte ich Tastenkürzel und Einfügen ein?',
        'Wähle in den Einstellungen ein Kürzel zum Halten oder Umschalten. Auf dem Mac benötigen Fn im Hintergrund und das Einfügen eventuell Zugriffsrechte in den Datenschutzeinstellungen. Falls Fn nicht funktioniert, versuche Strg + Umschalt + Leertaste.',
      ],
      [
        'Wie läuft Sona im Hintergrund weiter?',
        'Schließe das Fenster. Sona bleibt in der Menüleiste des Mac oder im Windows-Infobereich. Von dort aus kannst du Sona öffnen oder beenden. Den Autostart findest du in den Einstellungen.',
      ],
      [
        'Welche Versionen gibt es?',
        'Version 1.2.0 läuft auf Macs mit Apple Silicon und Windows x64. Der Windows-Installer hat keine Authenticode-Signatur und die Mac-App ist nicht von Apple notarisiert. Dein System kann eine Warnung anzeigen. Für Linux x64 gibt es eine Beta als .deb und AppImage. Unter Wayland fügst du Text manuell ein.',
      ],
    ],
    get: 'Sona herunterladen',
    builds: 'Version 1.2.0 · macOS Apple Silicon und Windows x64 · Linux x64 (Beta)',
    releases: 'Alle Versionen',
    issues: 'Problem melden',
  },
};
