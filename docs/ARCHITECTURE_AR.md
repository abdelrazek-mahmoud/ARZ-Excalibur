# التوثيق المعماري لمشروع `ARZ-Excalibur` (Adobe Premiere)

## المعمارية الهندسية الهجينة (`Rust Native Core` + `CEP Thin Bridge`)

صُمم **`ARZ-Excalibur`** بلغة **Rust** لتوفير سرعة استجابة أقل من `2ms` واستهلاك ذاكرة منخفض جداً حتى مع ملفات بريسيت تتجاوز `1 GB`:

1. **النواة الأصلية (`ARZ-Excalibur.exe` — Rust):**
   - **`src/win32_input.rs`:** محرك اختصارات ثلاثي الطبقات (`WH_KEYBOARD_LL` + `RegisterHotKey` المقيد بنافذة بريمير + `GetAsyncKeyState`) مع إيقاظ لحظي للنوافذ المخفية وتفاعل مباشر مع شريط القوائم (`GetMenu` / `WM_COMMAND`).
   - **`src/premiere_presets.rs`:** محلل XML متدفق (`BufReader` + `quick-xml`) يتخطى البيانات الثنائية الضخمة، يدعم بريسيتات الاختصارات والصوت والانتقالات وبريسيتات Adobe المدمجة (`Factory Presets` و`Lumetri Presets`)، مع حفظ كاش فوري في `%APPDATA%\ARZ-Excalibur\presets_cache_v2.json`.
   - **`src/catalog.rs` & `src/search.rs`:** فهرس أوامر وفلاتر متكامل يدمج القاموس المدمج مع القائمة الحية المسحوبة من Adobe Premiere (`QE DOM`)، ومحرك بحث بدون تخصيص ذاكرة متكرر.
   - **`src/preview_renderer.rs` & `src/main.rs`:** شبكة كروت افتراضية (`Virtualized 3-Column Grid` عبر `show_rows`) ترسم الصفوف المرئية فقط بسرعة `60 FPS` مع معالجة فريم التايملاين في خيط خلفي مستقل تماماً عن الكتابة.
   - **`src/math_expr.rs` & `src/macro_engine.rs`:** حاسبة القيم النسبية (`+`, `-`, `*`, `/`, `%`) ومشغل أوامر الماكرو المتسلسلة.
2. **جسر ولوحة التحكم داخل Adobe Premiere (`premiere-bridge/com.arz.excalibur.bridge`):**
   - **`client/bridge.js` & `host/arz_premiere.jsx`:** يدير تشغيل وإغلاق المحرك تلقائياً مع Adobe Premiere، ويزامن كل الفلاتر والإضافات الخارجية والانتقالات حياً عبر `qe.project.get*List()` على المنفذ المحلي `127.0.0.1:49872`.
   - **`client/settings.html`:** لوحة تحكم قابلة للتثبيت (`Window > Extensions > ARZ Excalibur`) بتبويبين (`Commands & Presets` و`General Settings`) مع زر تشغيل مباشر للـ Command Bar بالتصميم الزجاجي الشفاف.
