/** Languages offered as a hint for speech recognition, in their own names. Automatic detection covers many more. */
export const LANGUAGES: [string, string][] = [
  ['af', 'Afrikaans'], ['am', 'አማርኛ'], ['ar', 'العربية'], ['az', 'Azərbaycanca'], ['bg', 'Български'], ['bn', 'বাংলা'], ['ca', 'Català'], ['cs', 'Čeština'], ['da', 'Dansk'], ['de', 'Deutsch'], ['el', 'Ελληνικά'],
  ['en', 'English'], ['es', 'Español'], ['et', 'Eesti'], ['fa', 'فارسی'], ['fi', 'Suomi'], ['tl', 'Filipino'], ['fr', 'Français'], ['gu', 'ગુજરાતી'], ['ha', 'Hausa'], ['he', 'עברית'], ['hi', 'हिन्दी'], ['hr', 'Hrvatski'],
  ['hu', 'Magyar'], ['hy', 'Հայերեն'], ['id', 'Bahasa Indonesia'], ['ig', 'Igbo'], ['is', 'Íslenska'], ['it', 'Italiano'], ['ja', '日本語'], ['ka', 'ქართული'], ['kk', 'Қазақша'], ['km', 'ខ្មែរ'], ['kn', 'ಕನ್ನಡ'], ['ko', '한국어'],
  ['rw', 'Kinyarwanda'], ['sw', 'Kiswahili'], ['lo', 'ລາວ'], ['lv', 'Latviešu'], ['ln', 'Lingála'], ['lt', 'Lietuvių'], ['lg', 'Luganda'], ['mk', 'Македонски'], ['ml', 'മലയാളം'], ['mr', 'मराठी'], ['ms', 'Bahasa Melayu'],
  ['my', 'မြန်မာ'], ['ne', 'नेपाली'], ['nl', 'Nederlands'], ['no', 'Norsk'], ['pa', 'ਪੰਜਾਬੀ'], ['pl', 'Polski'], ['pt', 'Português'], ['ro', 'Română'], ['ru', 'Русский'], ['si', 'සිංහල'], ['sk', 'Slovenčina'], ['sl', 'Slovenščina'],
  ['so', 'Soomaali'], ['sq', 'Shqip'], ['sr', 'Српски'], ['sv', 'Svenska'], ['ta', 'தமிழ்'], ['te', 'తెలుగు'], ['th', 'ไทย'], ['tr', 'Türkçe'], ['uk', 'Українська'], ['ur', 'اردو'], ['uz', 'Oʻzbekcha'], ['vi', 'Tiếng Việt'],
  ['yo', 'Yorùbá'], ['zh', '中文'], ['zu', 'isiZulu'],
]
/** Not among the languages Whisper was trained on. */
export const OFFLINE_MISSING = ['rw', 'ig', 'lg', 'zu']
