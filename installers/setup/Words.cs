using System.Collections.Generic;

namespace Hesper
{
    /// Everything the installer says. An AI wrote the Arabic; a native reader should check it.
    static class Words
    {
        public static readonly string[] Languages = { "en", "fr", "ar" };
        public static readonly Dictionary<string, string> Names = new Dictionary<string, string> { { "en", "English" }, { "fr", "Français" }, { "ar", "العربية" } };

        static readonly Dictionary<string, string[]> all = new Dictionary<string, string[]>
        {
            { "title", new[] { "Install Hesper", "Installer Hesper", "تثبيت Hesper" } },
            { "host.head", new[] { "Reach this PC from anywhere", "Votre PC, où que vous soyez", "حاسوبك معك أينما كنت" } },
            { "host.text", new[] { "Install Hesper on the PC you want to use from your phone or another computer.", "Installez Hesper sur le PC que vous voulez utiliser depuis votre téléphone ou un autre ordinateur.", "ثبّت Hesper على الحاسوب الذي تريد استخدامه من هاتفك أو من حاسوب آخر." } },
            { "host.note", new[] { "Windows will ask for your permission. A running stream will stop.", "Windows demandera votre autorisation. Une diffusion en cours s'arrêtera.", "سيطلب Windows إذنك. سيتوقف أي بث جارٍ." } },
            { "client.head", new[] { "Open your PC from here", "Ouvrez votre PC d'ici", "افتح حاسوبك من هنا" } },
            { "client.text", new[] { "Install Hesper on this computer, then connect it to your PC once.", "Installez Hesper sur cet ordinateur, puis associez-le une fois à votre PC.", "ثبّت Hesper على هذا الجهاز، ثم اربطه بحاسوبك مرة واحدة." } },
            { "client.note", new[] { "Only for your own Windows account.", "Uniquement pour votre compte Windows.", "لحسابك في Windows فقط." } },
            { "update.head", new[] { "Update Hesper", "Mettre à jour Hesper", "تحديث Hesper" } },
            { "update.text", new[] { "Your connected devices and settings stay as they are.", "Vos appareils associés et vos réglages sont conservés.", "تبقى أجهزتك المرتبطة وإعداداتك كما هي." } },
            { "install", new[] { "Install", "Installer", "تثبيت" } },
            { "update", new[] { "Update", "Mettre à jour", "تحديث" } },
            { "work.head", new[] { "Installing Hesper", "Installation de Hesper", "يجري تثبيت Hesper" } },
            { "work.ask", new[] { "Waiting for your permission in Windows", "En attente de votre autorisation dans Windows", "في انتظار إذنك في Windows" } },
            { "work.unpack", new[] { "Getting the files ready", "Préparation des fichiers", "يجري تجهيز الملفات" } },
            { "work.engine", new[] { "Installing the engine. This is the longest part.", "Installation du moteur. C'est l'étape la plus longue.", "يجري تثبيت المحرّك، وهي أطول خطوة." } },
            { "work.app", new[] { "Adding Hesper to Windows", "Ajout de Hesper à Windows", "تجري إضافة Hesper إلى Windows" } },
            { "done.head", new[] { "Hesper is ready", "Hesper est prêt", "Hesper جاهز" } },
            { "host.done", new[] { "Find it next to the clock. It starts by itself when you sign in.", "Il se trouve à côté de l'horloge et démarre tout seul à l'ouverture de session.", "تجده بجانب الساعة، ويعمل تلقائيًا عند تسجيل الدخول." } },
            { "client.done", new[] { "Find it in the Start menu as Hesper Client.", "Il se trouve dans le menu Démarrer sous le nom Hesper Client.", "تجده في قائمة ابدأ باسم Hesper Client." } },
            { "restart.head", new[] { "Almost ready", "Presque prêt", "أوشك على الانتهاء" } },
            { "restart", new[] { "Restart the PC to finish. Hesper then starts when you sign in.", "Redémarrez le PC pour terminer. Hesper démarrera ensuite à l'ouverture de session.", "أعد تشغيل الحاسوب لإكمال التثبيت. بعدها يعمل Hesper عند تسجيل الدخول." } },
            { "run", new[] { "Open Hesper", "Ouvrir Hesper", "فتح Hesper" } },
            { "close", new[] { "Close", "Fermer", "إغلاق" } },
            { "minimize", new[] { "Minimize", "Réduire", "تصغير" } },
            { "back", new[] { "Back", "Retour", "رجوع" } },
            { "again", new[] { "Try again", "Réessayer", "حاول مجددًا" } },
            { "details", new[] { "Show details", "Voir les détails", "عرض التفاصيل" } },
            { "fail.head", new[] { "Hesper was not installed", "Hesper n'a pas été installé", "لم يُثبَّت Hesper" } },
            { "fail", new[] { "Something went wrong. You can try again.", "Un problème est survenu. Vous pouvez réessayer.", "حدث خطأ. يمكنك المحاولة مجددًا." } },
            { "refused", new[] { "Windows did not get your permission. Nothing was changed.", "Windows n'a pas reçu votre autorisation. Rien n'a été modifié.", "لم يحصل Windows على إذنك. لم يتغيّر شيء." } },
            { "open", new[] { "Hesper is open. Close it, then try again.", "Hesper est ouvert. Fermez-le, puis réessayez.", "Hesper مفتوح. أغلقه ثم حاول مجددًا." } },
            { "space", new[] { "There is not enough free space on the disk. Free up about 500 MB, then try again.", "Il n'y a pas assez d'espace sur le disque. Libérez environ 500 Mo, puis réessayez.", "لا توجد مساحة كافية على القرص. أفرغ نحو 500 ميغابايت ثم حاول مجددًا." } },
            { "damaged", new[] { "This file is damaged. Download or copy it again.", "Ce fichier est endommagé. Téléchargez-le ou copiez-le à nouveau.", "هذا الملف تالف. نزّله أو انسخه من جديد." } },
            { "engine", new[] { "The engine does not start. Restart the PC, then try again. Your devices and settings are kept.", "Le moteur ne démarre pas. Redémarrez le PC, puis réessayez. Vos appareils et vos réglages sont conservés.", "المحرّك لا يعمل. أعد تشغيل الحاسوب ثم حاول مجددًا. أجهزتك وإعداداتك محفوظة." } },
            { "licences", new[] { "Licences", "Licences", "التراخيص" } },
            { "licences.text", new[] { "Hesper is free software, under the GPL 3.0. You may use, study, change and share it.", "Hesper est un logiciel libre, sous licence GPL 3.0. Vous pouvez l'utiliser, l'étudier, le modifier et le partager.", "Hesper برنامج حر برخصة GPL 3.0. يمكنك استخدامه ودراسته وتعديله ومشاركته." } },
            { "source", new[] { "Save the source code", "Enregistrer le code source", "حفظ الشيفرة المصدرية" } },
            { "version", new[] { "Version {0}", "Version {0}", "الإصدار {0}" } },
        };

        public static IEnumerable<string> Keys { get { return all.Keys; } }

        public static string Say(string key, string language)
        {
            int at = System.Array.IndexOf(Languages, language);
            return all[key][at < 0 ? 0 : at];
        }
    }
}
