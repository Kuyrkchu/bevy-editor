'use strict';
const $=s=>document.querySelector(s), esc=s=>String(s).replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const icons={
 terminal:'M5 6l6 6-6 6m8 0h6M3 3h18v18H3z', home:'M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z',
 course:'M12 6Q8 3 2 5v14q6-2 10 1 4-3 10-1V5q-6-2-10 1v14', practice:'M7 7l-5 5 5 5m10-10 5 5-5 5m-3-14-4 18',
 cheatsheet:'M5 3h10l4 4v14H5zM9 10h6m-6 4h6m-6 4h4',
 sun:'M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0M12 1v2m0 18v2M1 12h2m18 0h2M4 4l1.5 1.5m13 13L20 20M4 20l1.5-1.5m13-13L20 4',
 moon:'M20 15A9 9 0 0 1 9 3a9 9 0 1 0 11 12z', bolt:'M14 2 4 14h7l-1 8 10-13h-7z',
 arrow:'M4 12h16m-7-7 7 7-7 7', back:'M20 12H4m7 7-7-7 7-7', down:'M6 9l6 6 6-6', right:'M9 6l6 6-6 6',
 rocket:'M9 15l-2-2c2-7 9-11 15-11 0 6-4 13-11 15zM9 9H5L2 13h5m8 2v4l-4 3v-5M6 17c-3 0-4 5-4 5s5-1 5-4m9-10a1.5 1.5 0 1 1-3 0 1.5 1.5 0 1 1 3 0',
 stack:'M2 7l10-5 10 5-10 5zM2 12l10 5 10-5M2 17l10 5 10-5', branch:'M6 3v13m3 2c5 0 9-3 9-9M9 19a3 3 0 1 1-6 0 3 3 0 1 1 6 0M21 6a3 3 0 1 1-6 0 3 3 0 1 1 6 0',
 box:'M12 2 3 7v10l9 5 9-5V7zM3 7l9 5 9-5m-9 5v10M8 4l9 5',
 tool:'M14 4a6 6 0 0 0-4 8l-7 7 2 2 7-7a6 6 0 0 0 8-7l-4 4-3-3 4-5z',
 clock:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v5l3 2',
 tick:'M4 12l5 5L20 6',copy:'M9 9h12v12H9zM15 5V3H3v12h2',reset:'M4 4v6h6M4 10a8 8 0 1 1 1 7',
 mark:'M6 3h12v18l-6-4-6 4z',search:'M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0m-2 5 6 6',
 award:'M6 3h12v6a6 6 0 0 1-12 0zM6 5H2q0 7 5 7m11-7h4q0 7-5 7m-5 3v6m-5 0h10',
 close:'M5 5l14 14M19 5 5 19',bulb:'M9 17c0-4-4-4-4-9a7 7 0 0 1 14 0c0 5-4 5-4 9zM10 21h4'
};
const I=(k,size=19)=>`<svg width="${size}" height="${size}" aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="${icons[k]}"/></svg>`;
icons.profile='M17 7a5 5 0 1 1-10 0 5 5 0 1 1 10 0M3 22v-2a7 6 0 0 1 7-6h4a7 6 0 0 1 7 6v2';
const tabs={home:'Курсы',course:'Уроки',practice:'Практика',cheatsheet:'Шпаргалка'};
const pad=n=>String(n).padStart(2,'0'), count=lessons.length;
const get=(k,f)=>{try{return JSON.parse(localStorage.getItem('golab_'+k))??f}catch{return f}};
let timer;
function toast(msg){const t=$('.toast'); t.textContent=msg;t.classList.add('on');clearTimeout(timer);timer=setTimeout(()=>t.classList.remove('on'),3000)}
const save=(k,v)=>{try{localStorage.setItem('golab_'+k,JSON.stringify(v))}catch{toast('Браузер запретил сохранение данных.')}};
// Public browser configuration only. Configure the providers in Supabase Auth.
// Never put OAuth secrets or a service-role key here.
const authConfig={url:'',publishableKey:'',providers:[]};
let db=null,user=null,scope='',localName='',syncTimer,syncing=false,pending=false;
const configured=()=>/^https:\/\/[a-z0-9-]+\.supabase\.co$/.test(authConfig.url)&&authConfig.publishableKey.startsWith('sb_publishable_');
const localProfiles=()=>get('profiles',[]).filter(p=>p&&/^[a-z0-9-]+$/.test(p.id)&&typeof p.name==='string');
function selectProfile(id){
 const p=localProfiles().find(p=>p.id===id);
 localName=p?.name||'';
 scope=p?'local_'+p.id+'_':'';
}
function switchProfile(id){
 save('active',id);location.hash='profile';location.reload()
}
function accountDialog(){
 const profiles=localProfiles();
 const options=['google','github'].map((p,i)=>{
 const name=i?'GitHub':'Google';
 return configured()&&authConfig.providers.includes(p)?
 `<button class="btn social" data-login="${p}">Продолжить через ${name} ${I('arrow')}</button>`:
 `<div class="social note">${name}<span>Не подключён</span></div>`
 }).join('');
 dialog('Профиль ученика',`<p>Выбери профиль или создай новый на этом устройстве. Профили на устройстве доступны всем, кто пользуется этим браузером.</p>
 <div class="profiles"><button data-local="" class="btn">Гость</button>${profiles.map(p=>`<button data-local="${p.id}" class="btn">${esc(p.name)}</button>`).join('')}</div>
 <form id="new-profile"><input aria-label="Имя профиля" id="nickname" placeholder="Твоё имя" required maxlength="28" autocomplete="off"><button class="btn primary">Создать</button></form>
 <small class="note">Первый профиль получит копию гостевого прогресса. Остальные начнут с нуля.</small>
 <div class="label">Регистрация и вход</div>${options}
 ${configured()?'<small class="note">При первом входе создаётся аккаунт. Отметки уроков, задач и тестов синхронизируются. Черновики кода остаются в браузере.</small>':''}`)
}
async function cloud(){
 if(!configured())return null;
 if(!db){
 const sdk=await import('https://cdn.jsdelivr.net/npm/@supabase/supabase-js@2.49.8/+esm');
 db=sdk.createClient(authConfig.url,authConfig.publishableKey,{auth:{flowType:'pkce',detectSessionInUrl:false,storageKey:'go-lab-session',storage:sessionStorage}})
 }
 return db
}
async function login(provider){
 if(!configured()||!['google','github'].includes(provider)||!authConfig.providers.includes(provider))return;
 try{
 const client=await cloud();
 const {error}=await client.auth.signInWithOAuth({provider,options:{redirectTo:location.origin+location.pathname}});
 if(error)throw error
 }catch{ $('#modal').close();toast('Не удалось начать вход. Попробуй снова.') }
}
async function logout(){
 try{
 clearTimeout(syncTimer);const {error}=await db.auth.signOut({scope:'local'});
 if(error)throw error;
 for(const k of ['drafts','answers','attempts','review','last','marked','solved','completed','quizzed'])localStorage.removeItem('golab_'+scope+k);
 switchProfile('')
 }catch{toast('Не удалось завершить сеанс. Повтори попытку.')}
}
function queueSync(){
 if(!user)return;
 clearTimeout(syncTimer);syncTimer=setTimeout(syncProgress,800)
}
async function syncProgress(){
 if(!user)return;
 if(syncing){pending=true;return}
 syncing=true;
 try{
 const {data,error}=await db.auth.getUser();
 if(error||data.user?.id!==user.id)throw Error();
 const saved=data.user.user_metadata.golab_v3||{},payload={};
 for(const k of ['completed','quizzed','solved']){
 const s=sets[k];
 if(Array.isArray(saved[k]))for(const n of saved[k])if(Number.isInteger(n)&&lessons[n])s.add(n);
 save(scope+k,[...s]);payload[k]=[...s].sort((a,b)=>a-b);
 }
 if(JSON.stringify(payload)!==JSON.stringify(saved)){
 const res=await db.auth.updateUser({data:{golab_v3:payload}});
 if(res.error)throw res.error;
 }
 tools();if(route==='profile')$('#app').innerHTML=profile();
 }catch{toast('Нет синхронизации. Результаты сохранены в браузере.')}
 finally{syncing=false;if(pending){pending=false;queueSync()}}
}
async function boot(){
 selectProfile(get('active',''));
 if(configured()){
 try{
 const url=new URL(location.href),code=url.searchParams.get('code');
 if(code||url.searchParams.has('error'))history.replaceState(null,'',url.pathname+'#profile');
 if(url.searchParams.has('error'))throw Error();
 if(code||sessionStorage.getItem('go-lab-session')){
 const client=await cloud();
 if(code){const {error}=await client.auth.exchangeCodeForSession(code);if(error)throw error}
 const {data,error}=await client.auth.getUser();
 if(error||!data.user)throw Error();
 user=data.user;scope='uid_'+user.id+'_';
 }
 }catch{toast('Вход не завершён. Доступно обучение на устройстве.')}
 }
 loadStudent();tools();render();if(user)syncProgress()
}
document.addEventListener('submit',e=>{
 if(e.target.id!=='new-profile')return;
 e.preventDefault();
 const name=$('#nickname').value.trim(),profiles=localProfiles();
 if(!name||profiles.some(p=>p.name.toLowerCase()===name.toLowerCase())){$('#nickname').setCustomValidity('Введи новое имя');$('#nickname').reportValidity();return}
 const id=crypto.randomUUID();
 if(!profiles.length){
 for(const k of ['drafts','answers','attempts','review','last','marked','solved','completed','quizzed']){const v=get(k,null);if(v!==null)save('local_'+id+'_'+k,v)}
 }
 save('profiles',[...profiles,{id,name}]);switchProfile(id)
});

let sets,completed,solved,quizzed,marked,drafts,answers,attempts,review;
function persist(k,v){save(scope+k,v);if(['completed','solved','quizzed'].includes(k))queueSync()}
function loadStudent(){
 const read=(k,f)=>get(scope+k,f);
 sets=Object.fromEntries(['completed','solved','quizzed','marked'].map(k=>[k,new Set(read(k,[]).filter(n=>Number.isInteger(n)&&lessons[n]))]));
 ({completed,solved,quizzed,marked}=sets);
 drafts=read('drafts',{});answers=read('answers',{});attempts=read('attempts',{});review=new Set(read('review',[]));last=read('last',0);
}
const xp=()=>completed.size*30+solved.size*15+quizzed.size*10;
function reward(key,n,v){if(sets[key].has(n))return;sets[key].add(n);persist(key,[...sets[key]]);tools();toast('+'+v+' XP · '+({completed:'Урок пройден',solved:'Задание зачтено',quizzed:'Правильный ответ'})[key])}
let dark=get('theme','dark')!=='light',last=0,current,route,filter='all',query='',undo;
const list=m=>lessons.filter(l=>l.module===m);
const minutes=ls=>ls.reduce((s,l)=>s+l.minutes,0);
function tools(){
 document.body.classList.toggle('light',!dark);
 $('#profile-link').innerHTML=I('profile')+'<span>'+esc(String(user?(user.user_metadata?.name||'Кабинет'):(localName||'Кабинет')).slice(0,12))+'</span>';
 $('#theme').innerHTML=I(dark?'sun':'moon',20);
 $('#xp').innerHTML=I('bolt',17)+xp()+' XP';
}
$('.logo').innerHTML='<svg viewBox="0 0 36 30" width="38" height="32" fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="3.6"><path d="M2 10h10M6 15h5M2 20h8M17 7l8 8-8 8m8 0h8"/></svg>';
function dialog(title,content){
 const m=$('#modal');m.innerHTML=`<div class="between"><h2>${title}</h2><button class="icon" id="close" aria-label="Закрыть">${I('close')}</button></div>${content}`;m.showModal();
}
function row(l,task=false){
 const ok=(task?solved:completed).has(l.id);
 return `<a class="row ${ok?'done':''}" href="#lesson-${l.id}${task?'-task':''}"><span class="no">${ok?I('tick',16):pad(sequence.indexOf(l)+1)}</span><div><b>${esc(l.title)}</b>${route==='home'?'':'<p>'+esc(task?l.task:l.summary)+'</p>'}</div>${marked.has(l.id)?I('mark',16):''}<small>${l.minutes} мин</small>${I('right',17)}</a>`
}
function mod(m,open=false){
 const ls=list(m),n=ls.filter(l=>completed.has(l.id)).length;
 return `<details class="module card tone${m}" ${open?'open':''}><summary><span class="badge">${I(modules[m].icon,24)}</span><div><small>Модуль ${pad(tracks.flatMap(t=>t.mods).indexOf(m)+1)}</small><h3>${modules[m].title}</h3></div><div class="mcount">${n} / ${ls.length}<div class="bar"><i style="width:${100*n/ls.length}%"></i></div></div>${I('down')}</summary>${ls.map(l=>row(l)).join('')}</details>`
}
const drills=[["fmt.Println(2 + 3)", "5", "23", "2 + 3", "Сначала Go вычисляет сумму. Кавычек вокруг чисел нет."], ["fmt.Print(\"A\")~fmt.Println(\"B\", \"C\")", "AB C", "A B C", "ABC", "Print не переносит строку. Println вставляет пробел только между своими аргументами."], ["x := 2~x, y := 5, x~fmt.Println(x, y)", "5 2", "5 5", "2 5", "Сначала вычисляются обе правые части. Новая переменная y получает прежнее значение x."], ["var ready bool~fmt.Println(ready)", "false", "true", "nil", "Нулевое значение bool равно false. nil к этому типу неприменим."], ["const n = 2~fmt.Println(n * 4)", "8", "24", "Ошибка компиляции", "Использовать константу в выражении можно. Запрещено менять саму константу."], ["fmt.Println(17/5, 17%5)", "3 2", "3.4 2", "3 4", "Пять помещается в семнадцати три раза, остаток равен двум."], ["x := 5~if x > 5 { fmt.Print(\"A\") } else { fmt.Print(\"B\") }", "B", "A", "AB", "Строгое сравнение > не включает равенство."], ["n := 0~for i := 1; i < 4; i++ { n += i }~fmt.Print(n)", "6", "10", "3", "Счётчик проходит значения 1, 2 и 3. При i = 4 условие ложно."], ["switch 3 {~case 2, 3: fmt.Print(\"A\")~default: fmt.Print(\"B\")~}", "A", "AB", "B", "Значение 3 есть в первом case. После совпадения выполнение switch завершается."], ["func f(n int) int { return n+1 }~func main() { fmt.Println(f(f(3))) }", "5", "4", "6", "Внутренний вызов вернул 4, внешний прибавил ещё единицу."], ["func pair() (int,int) { return 7, 3 }~func main() { _, b := pair(); fmt.Print(b) }", "3", "7", "7 3", "Подчёркивание отбрасывает первое значение."], ["x := 1~defer fmt.Print(x)~x = 2~fmt.Print(x)", "21", "22", "12", "Аргумент отложенного вызова вычисляется сразу, а вывод происходит при выходе из функции."], ["s := []int{1, 2, 3}~a := s[1:]~a[0] = 9~fmt.Print(s[1])", "9", "2", "1", "Оба среза используют общий базовый массив. a[0] и s[1] указывают на одну ячейку."], ["s := make([]int, 0, 3)~s = append(s, 9)~fmt.Println(len(s), cap(s))", "1 3", "3 3", "1 1", "Ёмкости достаточно, поэтому длина увеличится на один, а ёмкость останется прежней."], ["m := map[string]int{\"x\":0}~v, ok := m[\"y\"]~fmt.Println(v, ok)", "0 false", "0 true", "nil false", "Отсутствующий ключ даёт нулевое значение и false. Для ключа x вернулось бы true."], ["for i := range []int{8, 9} { fmt.Print(i) }", "01", "89", "12", "При одной переменной range по срезу выдаёт индексы."], ["s := \"Я!\"~fmt.Println(len(s), len([]rune(s)))", "3 2", "2 2", "4 2", "Буква Я в UTF-8 занимает два байта. Знак ! — один байт."], ["x := 3~p := &x~*p += 2~fmt.Print(x)", "5", "3", "2", "Присваивание через *p меняет сам x."], ["type Item struct { N int }~a := Item{N: 5}~b := a~b.N = 7~fmt.Print(a.N)", "5", "7", "0", "При присваивании структуры её целочисленное поле копируется."], ["type C struct { N int }~func (c C) Inc() { c.N++ }~func main() { c := C{}; c.Inc(); fmt.Print(c.N) }", "0", "1", "Ошибка компиляции", "Метод получает копию. Чтобы изменить исходный объект, укажи получатель *C."], ["var err error~fmt.Print(err == nil)", "true", "false", "panic", "Нулевое значение переменной интерфейса error — nil."], ["fmt.Println(\"go run .\")", "go run .", "Запустится Go", "Ошибка компиляции", "В кавычках написан обычный текст. Выполнить команду можно в терминале."], ["type Item struct { ID int; hidden int }~b, _ := json.Marshal(Item{2, 3})~fmt.Print(string(b))", "{\"ID\":2}", "{\"ID\":2,\"hidden\":3}", "{}", "Поле hidden не экспортируется. В полноценной программе проверяй ошибку Marshal."], ["var wg sync.WaitGroup~wg.Add(1)~go func(){ defer wg.Done(); fmt.Print(\"A\") }()~wg.Wait()~fmt.Print(\"B\")", "AB", "BA", "Порядок неизвестен", "Wait вернётся после Done, а Done отложен до завершения вывода A."], ["ch := make(chan int, 2)~ch <- 7~ch <- 8~fmt.Print(<-ch)", "7", "8", "15", "Канал возвращает значения в порядке отправки. В буфере осталось число 8."], ["func add(a,b int) int { return a-b }~func main(){ fmt.Print(add(2,3) == 5) }", "false", "true", "5", "Такой тест поймает ошибку. Вместо суммы функция вернула −1."], ["args := []string{\"app\", \"Go\", \"Linux\"}~fmt.Print(args[1])", "Go", "app", "Linux", "В срезе аргументов индекс 0 занимает имя программы."], ["fmt.Print(filepath.Base(\"/tmp/src/main.go\"))", "main.go", "/tmp/src", ".go", "Base оставляет последний элемент пути."], ["fmt.Print(strings.ToUpper(\"Go 42\"))", "GO 42", "GO42", "Go 42", "Пробелы и цифры при переходе в верхний регистр не меняются."], ["s := bufio.NewScanner(strings.NewReader(\"a\\\\nb\"))~n := 0~for s.Scan() { n++ }~fmt.Print(n)", "2", "1", "3", "Scanner учитывает и последнюю строку без завершающего перевода."], ["var b bytes.Buffer~fmt.Fprint(&b, \"Go\")~fmt.Print(b.Len())", "2", "Go", "0", "Fprint записал два байта в буфер, а Len вернул их количество."], ["prices := []int{10, 0, 7}~n := 0~for _, p := range prices { n += p }~fmt.Print(n)", "17", "3", "10", "Цикл прибавляет сами цены, включая нулевую."], ["mode, ok := \"\", true~if !ok { mode = \"local\" }~fmt.Print(len(mode))", "0", "5", "true", "Ветка !ok не выполнится. Пустая строка имеет длину 0."], ["name := flag.String(\"name\", \"Go\", \"имя\")~fmt.Print(*name)", "Go", "name", "Адрес", "До Parse указатель уже содержит значение по умолчанию."], ["data := []byte(\"Go\\\\n\")~fmt.Print(len(data))", "3", "2", "4", "Перевод строки добавляет один байт."], ["fmt.Print(strings.HasPrefix(\"ERRORCODE\", \"ERROR \"))", "false", "true", "ERROR", "Последний символ префикса — пробел. В исходной строке на этом месте буква C."]];
const tracks=[
 {title:'Основы Go',level:'Для начинающих',mods:[0,1,2],icon:'rocket',desc:'Пиши функции, работай со строками и коллекциями. Разберись, когда использовать срезы и словари.',outcome:'Сможешь разобрать текст на слова и посчитать, сколько раз встречается каждое из них.',prereq:'Опыт программирования не требуется.'},
 {title:'Go на практике',level:'Средний уровень',mods:[3,4,6],icon:'stack',desc:'Разбери указатели, методы и горутины. Собери отчёт о продажах из JSON.',outcome:'Научишься обрабатывать ошибки и превращать данные из JSON в отчёт.',prereq:'Нужно знать функции, циклы, срезы и map.'},
 {title:'Go и Linux',level:'Средний уровень',mods:[5,7],icon:'terminal',desc:'Освой терминал, потоки и файлы. Напиши свою утилиту для анализа логов.',outcome:'Соберёшь программу, которая читает журнал из конвейера и считает сообщения об ошибках.',prereq:'Нужны основы Go, установленный Go и терминал.'}
];
const trackLessons=t=>t.mods.flatMap(list);
const sequence=tracks.flatMap(trackLessons);
const trackOf=l=>tracks.findIndex(t=>t.mods.includes(l.module));
const done=ls=>ls.filter(l=>completed.has(l.id)).length;
const pct=ls=>Math.round(100*done(ls)/ls.length);
const duration=ls=>Math.floor(minutes(ls)/60)+' ч '+minutes(ls)%60+' мин';
const nextIn=ls=>ls.find(l=>l.id===last&&!completed.has(last))||ls.find(l=>!completed.has(l.id))||ls[0];
function cover(t,i){
 return `<div class="cover"><div class="galaxy"><i></i><i></i><i></i>${I(t.icon,51)}</div><span>${t.level}</span><b>0${i+1}</b></div>`;
}
function courseCards(){
 return '<div class="tracks">'+tracks.map((t,i)=>{
 const ls=trackLessons(t);
 return `<a href="#track-${i}" class="card track t${i}">${cover(t,i)}<div class="info"><h3>${t.title}${I('arrow')}</h3><p>${t.desc}</p><div class="meta">${I('course',16)} ${ls.length} уроков <i></i>${I('clock',16)} ${duration(ls)}</div><div class="bar"><i style="width:${pct(ls)}%"></i></div><small>Пройдено ${done(ls)} из ${ls.length}</small></div></a>`
 }).join('')+'</div>'
}
function home(){
 const next=nextIn(sequence),begun=!!xp()||Object.keys(drafts).length||last;
 return `<section class="hero"><div><div class="eyebrow"><span></span> Школа программирования</div>
 <h1><em>Go</em> с нуля</h1>
 <p>От первой строки кода до своей утилиты для Linux. Пиши код, проверяй себя и учись на ошибках.</p>
 <div class="meta">${I('course',17)} 3 курса <i></i>${I('practice',18)} ${count} уроков <i></i>${I('clock',17)} ${duration(lessons)}</div>
 <a class="btn primary" href="#lesson-${next.id}">${completed.size===count?'Повторить курс':begun?'Продолжить обучение':'Начать обучение'} ${I('arrow',21)}</a></div><span class="sky" aria-hidden="true">✦<i>✧</i><b>✦</b></span></section>
 ${begun?`<a class="resume card" href="#lesson-${next.id}"><span class="badge">${I('course')}</span><div><small>${tracks[trackOf(next)].title} · ${next.minutes} мин</small><h3>${esc(next.title)}</h3></div><b>${pct(sequence)}%</b>${I('arrow')}</a>`:''}
 <div class="between heading"><h2>Курсы</h2><a href="#course">Все уроки ${I('arrow',17)}</a></div>${courseCards()}`
}
function capstone(i){
 if(i===0)return `<details class="card capstone"><summary><span class="badge">${I('award',23)}</span><div><small>Итоговая практика</small><h3>Словарь частот</h3></div>${I('down',18)}</summary>
 <div class="lab"><p>Напиши программу, которая считает, сколько раз в строке встречается слово go. Не учитывай регистр и лишние пробелы.</p>
 <ol><li>Приведи строку к нижнему регистру через strings.ToLower.</li><li>Раздели её на слова с помощью strings.Fields.</li><li>В цикле увеличивай счётчик каждого слова в map[string]int.</li></ol>
 <p>Проверь себя на трёх примерах. Нажми на строку, чтобы увидеть ожидаемый ответ и объяснение.</p>
 ${[['Go go Linux','2','Go и go после преобразования дают одинаковый ключ.'],['goal  go   gopher','1','Учитывай только целое слово. Двойные пробелы не создают новых слов.'],['Linux','0','Для отсутствующего ключа словарь вернёт нулевое значение.']].map(([str,v,t])=>`<details class="case"><summary><code>${str}</code>${I('down',16)}</summary><p><strong>${v}</strong> · ${t}</p></details>`).join('')}
 <details class="solution"><summary>Сравнить с решением ${I('down',16)}</summary>
 ${sample(wordCount)}
 <div class="actions"><button class="back" data-copy="words">${I('copy',16)} Скопировать</button><a class="back" href="https://go.dev/play/" target="_blank" rel="noopener">Запустить в Go Playground ↗</a></div>
 <p>Исследуй ограничение. Почему go, с запятой не совпадает с go? Попробуй убрать знаки препинания через strings.Trim.</p></details></div></details>`;
 const l=lessons[i===1?31:35];
 return `<a href="#lesson-${l.id}" class="card resume"><span class="badge">${I('award',23)}</span><div><small>Итоговый проект</small><h3>${esc(l.title.split(' · ')[1])}</h3></div><b>${I('arrow')}</b></a>`
}
const wordCount=`package main

import (
    "fmt"
    "strings"
)

func main() {
    text := "Go go Linux"
    counts := map[string]int{}
    for _, word := range strings.Fields(strings.ToLower(text)) {
        counts[word]++
    }
    fmt.Println(counts["go"])
}`;
function trackPage(i){
 const t=tracks[i],ls=trackLessons(t);
 return `<a href="#home" class="back">${I('back')} Все курсы</a><section class="intro t${i} card"><div><div class="label">${t.level} · ${duration(ls)}</div><h1>${t.title}</h1><p>${t.outcome}</p><p class="note">${t.prereq}</p><a class="btn primary" href="#lesson-${nextIn(ls).id}">${done(ls)===ls.length?'Повторить':done(ls)?'Продолжить':'Начать курс'} ${I('arrow')}</a></div><div class="ring" style="--pct:${pct(ls)}%"><strong>${pct(ls)}%</strong></div></section>
 <div class="between heading"><h2>Программа курса</h2><small>${done(ls)} / ${ls.length}</small></div>${t.mods.map(m=>mod(m,true)).join('')}${capstone(i)}`
}
function challenge(l){
 const [code,right,a,b,explain]=drills[l.id],key=(l.id*7+Math.floor(l.id/3)+1)%3,opts=[a,b];opts.splice(key,0,right);
 const choice=attempts[l.id],correct=choice===key;
 return `<div class="label">Чтение кода</div><h3>Что выведет этот фрагмент?</h3>${sample(code.replaceAll('~','\n'))}
 <div class="predictions">${opts.map((op,i)=>`<button data-guess="${i}" class="btn ${choice===i?correct?'pass':'miss':''}" ${correct?'disabled':''}>${esc(op)}</button>`).join('')}</div>
 <div class="remark" role="status">${choice==null?'':correct?'Верно! '+esc(explain):'Пока неверно. Разбери код по строкам. Этот пример появился в кабинете для повторения.'}</div>${correct?`<button id="again" class="back">${I('reset',16)} Повторить</button>`:''}`
}
function profile(){
 const name=String(user?(user.user_metadata?.name||'Ученик'):(localName||'Гость')),ls=sequence.filter(l=>review.has(l.id)),n=nextIn(sequence);
 return `<section class="card person"><div class="avatar">${esc([...name][0].toUpperCase())}</div><div><small>${user?'Аккаунт · '+esc(user.app_metadata.provider):'На этом устройстве'}</small><h2>${esc(name)}</h2></div>
 <div class="actions">${user?'<button id="logout" class="btn">Выйти</button>':'<button id="identity" class="btn primary">'+(localName?'Мой профиль':'Войти')+'</button>'}<button class="btn" id="manage">Копия прогресса</button></div></section>
 <div class="stats">${[['Уроки',completed.size+' / '+count],['Задачи',solved.size+' / '+count],['Самопроверка',quizzed.size+' / '+count],['Опыт',xp()+' XP']].map(([t,v])=>'<div class="card"><small>'+t+'</small><b>'+v+'</b></div>').join('')}</div>
 <div class="between heading"><h2>Мои курсы</h2><a href="#saved">${I('mark',16)} Закладки · ${marked.size}</a></div>${courseCards()}
 <div class="between heading"><h2>Повторить ошибки</h2><small>${ls.length}</small></div>
 <div class="card">${ls.length?ls.map(l=>row(l)).join(''):'<p class="empty">Сюда попадут уроки, в которых ты ошибся при чтении кода. Реши пример верно, чтобы убрать его из списка.</p>'}</div>
 <a href="#lesson-${n.id}" class="btn primary resume">Продолжить · ${esc(n.title)} ${I('arrow')}</a>`
}
function catalog(){
 const train=route==='practice',cheat=route==='cheatsheet';
 const filters=train?{all:'Все задачи',todo:'Осталось решить',solved:'Решённые',marked:'Закладки'}:{all:'Все уроки',todo:'Осталось пройти',completed:'Пройденные',marked:'Закладки'};
 return `<h1>${tabs[route]}</h1><div class="search">${I('search')}<input type="search" aria-label="Поиск" placeholder="Поиск по теме или коду" value="${esc(query)}"></div>
 ${cheat?'':`<div class="filters">${Object.entries(filters).map(([id,t])=>`<button data-filter="${id}" aria-pressed="${filter===id}">${t}</button>`).join('')}</div>`}<section id="results"></section>`
}
function results(){
 const match=s=>s.toLowerCase().includes(query.trim().toLowerCase());
 let html='';
 if(route==='cheatsheet')html=snippets.map(([name,code,desc],i)=>match(name+code+desc)?`<article class="card snippet"><div class="between"><h3>${esc(name)}</h3><button data-copy="${i}" class="icon" aria-label="Скопировать код">${I('copy')}</button></div><p>${esc(desc)}</p>${sample(code)}</article>`:'').join('');
 else {
 const a=route==='practice',full=route==='course'&&!query&&filter==='all';
 const ls=sequence.filter(l=>match([l.title,l.example,l.task,l.summary,modules[l.module].title].join(' '))&&(filter==='all'||(filter==='todo'?!(a?solved:completed).has(l.id):sets[filter].has(l.id))));
 if(ls.length)html=full?tracks.flatMap(t=>t.mods.map(m=>mod(m,true))).join(''):'<div class="card">'+ls.map(l=>row(l,a)).join('')+'</div>';
 }
 $('#results').className=route==='cheatsheet'?'grid':'';
 $('#results').innerHTML=html||'<p class="card empty">'+(filter==='marked'&&!query?'Закладок пока нет. Открой урок и нажми значок закладки рядом с названием.':'Ничего не найдено. Измени фильтр или запрос.')+'</p>'
}
function sample(code){
 const re=/("(?:\\.|[^"\\])*"|`[^`]*`|\/\/[^\n]*|#[^\n]*|\b(?:package|func|import|var|const|if|else|for|range|struct|return|case|switch|type|defer|go|chan|map|default|nil|int|string|bool)\b|\b\d+\b|\b\w+(?=\())/g;
 return '<pre><code>'+code.split(re).map((w,i)=>i%2?`<span class="s${/^["`]/.test(w)?1:/^[\/#]/.test(w)?2:/^[A-Z0-9]/.test(w)?3:4}">${esc(w)}</span>`:esc(w)).join('')+'</code></pre>'
}
function quiz(l){
 const q=l.quiz,a=answers[l.id],good=quizzed.has(l.id);
 return `<div class="label">Самопроверка · 10 XP</div><h3>${esc(q.question)}</h3><div class="options">${q.choices.map((t,i)=>`<button data-answer="${i}" class="${good&&i===q.correct?'pass':!good&&a===i?'fail':''}" ${good?'disabled':''}><span>${'ABCD'[i]}</span>${esc(t)}</button>`).join('')}</div><div role="status" class="remark">${good?'Верно! '+esc(q.explain):a!==undefined?'Попробуй ещё раз. Подсказка есть в теории.':''}</div>`
}
function lesson(l){
 const n=l.id,idx=sequence.indexOf(l),ti=trackOf(l),ls=trackLessons(tracks[ti]);
 return `<div class="between"><a class="back" href="#track-${ti}">${I('back')} ${tracks[ti].title}</a><button id="bookmark" class="icon" aria-label="Закладка" aria-pressed="${marked.has(n)}">${I('mark',22)}</button></div>
 <div class="label">Урок ${pad(ls.indexOf(l)+1)} из ${ls.length} · ${l.minutes} мин</div>
 <h1>${esc(l.title)}</h1>
 <div class="lesson"><article class="card theory"><h2>Как это работает</h2><p>${esc(l.body)}</p><ul>${l.points.map(p=>'<li>'+esc(p)+'</li>').join('')}</ul>
 <div class="between"><strong>Пример</strong><button class="icon" data-copy="example" aria-label="Скопировать пример">${I('copy',17)}</button></div>${sample(l.example)}
 ${l.exampleNotes.map(t=>'<p>'+esc(t)+'</p>').join('')}<div class="hint">${I('bulb')} ${esc(l.tip)}</div><section id="drill">${challenge(l)}</section></article>
 <section class="card task" id="task"><div class="label">${solved.has(n)?'Задание зачтено ✓':'Практика · 15 XP'}</div><h2>Твоя задача</h2><p>${esc(l.task)}</p>
 <div class="editor"><div class="file">${I('practice')} main.go <button class="icon" id="reset" title="Сбросить код" aria-label="Сбросить код">${I('reset',17)}</button><button class="icon" data-copy="editor" aria-label="Скопировать программу" title="Скопировать">${I('copy',17)}</button></div>
 <textarea id="code" spellcheck="false" autocorrect="off" autocapitalize="off" wrap="off" aria-label="Редактор Go" rows="${Math.max(9,l.starter.split('\n').length+2)}">${esc(drafts[n]??l.starter)}</textarea></div>
 <div class="actions"><button id="check" class="btn primary">${I('tick')} Проверить</button><button class="btn" id="help">Подсказка</button></div>
 <div id="feedback" role="status"></div>
 <small class="note">Здесь проверяется структура кода. Для запуска скопируй программу в <a target="_blank" rel="noopener" href="https://go.dev/play/">Go Playground ↗</a> или выполни go run . в терминале.</small>
 <details class="solution"><summary>Показать решение ${I('down',16)}</summary>${sample(l.solution)}<button class="back" data-copy="solution">${I('copy',16)} Скопировать решение</button><p>Ожидаемый вывод</p>${sample(l.expected)}</details>
 </section></div>
 <section class="card quiz">${quiz(l)}</section>
 <div class="finish">${idx?`<a class="back" href="#lesson-${sequence[idx-1].id}">${I('back')} Назад</a>`:''}<button class="btn" id="finish" ${completed.has(n)?'disabled':''}>${completed.has(n)?'Пройдено ✓':'Отметить изученным'}</button>
 <a class="btn primary" href="#${idx+1<count?'lesson-'+sequence[idx+1].id:'home'}">${idx+1<count?'Дальше':'К обзору'} ${I('arrow')}</a></div>`
}
function checkSolution(src,l){
 const err=msg=>({ok:false,msg});
 if(src.length>30000)return err('Сократи программу до 30 000 символов.');
 const tokens=src.match(/"(?:\\.|[^"\\\n])*"|`[^`]*`|'(?:\\.|[^'\\\n])*'|\/\/[^\n]*|\/\*[\s\S]*?\*\/|\w+(?:\.\d+)?|:=|==|!=|>=|<=|\+\+|<-|\S/g)||[];
 const stack=[],pairs={'}':'{',')':'(',']':'['};
 for(const t of tokens){
  if(['"',"'",'`'].includes(t))return err('Проверь, закрыты ли кавычки.');
  if('([{'.includes(t))stack.push(t);
  if(')]}'.includes(t)&&stack.pop()!==pairs[t])return err('Проверь порядок скобок около '+t);
 }
 if(stack.length)return err('Не закрыта скобка '+stack.pop());
 const clean=src.replace(/"(?:\\.|[^"\\\n])*"|`[^`]*`|'(?:\\.|[^'\\\n])*'|\/\/[^\n]*|\/\*[\s\S]*?\*\//g,w=>w.startsWith('/')?' ':w.startsWith('`')&&w!=='`json:"name"`'?'""':w);
 if(!/^\s*package\s+main\b/.test(clean)||!/func\s+main\s*\(\s*\)\s*\{/.test(clean))return err('Верни package main и функцию func main() { … }.');
 const imports=clean.match(/\bimport\s*(?:\([^)]*\)|"[^"]+")/g)?.join(' ')||'';
 for(const name of l.solution.match(/import\s*(?:\([^)]*\)|"[^"]+")/)[0].match(/"[^"]+"/g))
  if(!imports.includes(name))return err('Проверь импорт пакета '+name+'.');
 const missing=l.checks.findIndex(r=>!(new RegExp(r,'s')).test(clean));
 if(missing>=0){
 const pieces=l.solution.split('\n').map(s=>s.trim()).filter(s=>s&&!l.starter.includes(s)&&s!=='}');
 const hint=pieces[Math.min(missing,pieces.length-1)]||l.task;
 return err('Не нашёл нужную конструкцию. Сравни со строкой из решения — '+hint);
 }
 return {ok:true,msg:'Основные конструкции найдены. Задание зачтено.'};
}
function feedback(msg,good=false){
 $('#feedback').innerHTML='<div class="hint '+(good?'pass':'')+'">'+esc(msg)+'</div>'
}
function check(){
 const result=checkSolution($('#code').value,current);
 if(result.ok){reward('solved',current.id,15);$('.task .label').textContent='Задание зачтено ✓'}
 feedback(result.msg,result.ok)
}
function render(){
 const hash=location.hash.slice(1),m=hash.match(/^lesson-(\d+)(-task)?$/);
 current=m?lessons[+m[1]]:null;
 const track=hash.match(/^track-([0-2])$/);
 route=current?'lesson':track?'track':hash==='profile'?'profile':hash==='saved'?'course':Object.hasOwn(tabs,hash)?hash:'home';
 query='';filter=hash==='saved'?'marked':'all';undo=null;
 $('nav').innerHTML=Object.entries(tabs).map(([id,t])=>`<a href="#${id}" ${(route==='lesson'?'course':route==='track'?'home':route)===id?'aria-current="page"':''}>${I(id,18)}${t}</a>`).join('');
 if(current){last=current.id;persist('last',last)}
 document.title=(current?.title||(track?tracks[+track[1]].title:route==='profile'?'Личный кабинет':tabs[route]))+' · GO//LAB';
 $('#app').innerHTML=current?lesson(current):track?trackPage(+track[1]):route==='profile'?profile():route==='home'?home():catalog();
 if($('#results'))results();
 window.scrollTo(0,0);
 if(current&&m[2])$('#task').scrollIntoView({block:'start'});
}
async function copy(code){
 try{await navigator.clipboard.writeText(code);toast('Код скопирован')}
 catch{dialog('Скопируй код','<textarea readonly rows="10">'+esc(code)+'</textarea>');$('#modal textarea').select()}
}
function progressDialog(){
 dialog('Твой прогресс',`<p>За изученный урок ты получаешь 30 XP, за задачу — 15 XP и за правильный ответ — 10 XP. Каждая награда начисляется один раз.</p>
 <p>${user?'Отметки об уроках, задачах и тестах синхронизируются с аккаунтом. Черновики хранятся в этом браузере.':'Результаты и черновики хранятся в этом браузере.'} Резервная копия включает закладки и написанный тобой код. При импорте отметки объединятся, а твои текущие черновики сохранятся.</p>
 <div class="actions"><button id="backup" class="btn primary">Скачать копию</button><button id="restore" class="btn">Импортировать</button></div><input hidden type="file" id="import" accept=".json">`);
}
function backup(){
 const obj={kind:'golab-v2',drafts,attempts,review:[...review],...Object.fromEntries(Object.entries(sets).map(([k,s])=>[k,[...s]]))};
 const a=document.createElement('a');a.href=URL.createObjectURL(new Blob([JSON.stringify(obj)],{type:'application/json'}));a.download='golab-progress.json';a.click();setTimeout(()=>URL.revokeObjectURL(a.href),2000)
}
async function restore(f){
 if(!f)return;
 try{
 if(f.size>5000000)throw Error();
 const data=JSON.parse(await f.text());
 if(data.kind!=='golab-v2'||!data.drafts||Object.keys(sets).some(k=>!Array.isArray(data[k])||!data[k].every(n=>Number.isInteger(n)&&lessons[n])))throw Error();
 for(const [k,s] of Object.entries(sets)){for(const n of data[k])s.add(n);persist(k,[...s])}
 for(const l of lessons)if(typeof data.drafts[l.id]==='string')drafts[l.id]??=data.drafts[l.id];
 if(Array.isArray(data.review))for(const n of data.review)if(Number.isInteger(n)&&lessons[n]&&attempts[n]==null)review.add(n);
 for(const l of lessons)if([0,1,2].includes(data.attempts?.[l.id]))attempts[l.id]??=data.attempts[l.id];
 persist('attempts',attempts);persist('review',[...review]);persist('drafts',drafts);tools();render();toast('Прогресс объединён')
 }catch{toast('Не удалось прочитать копию GO//LAB.')}
 $('#modal').close();
}
document.addEventListener('change',e=>{if(e.target.id==='import')restore(e.target.files[0])});
document.addEventListener('input',e=>{
 if(e.target.id==='nickname')e.target.setCustomValidity('');
 if(e.target.type==='search'){query=e.target.value;results()}
 if(e.target.id==='code'){drafts[current.id]=e.target.value;persist('drafts',drafts);$('#feedback').innerHTML='';undo=null}
});
document.addEventListener('keydown',e=>{
 if(e.target.id!=='code')return;
 if((e.ctrlKey||e.metaKey)&&e.key==='Enter'){e.preventDefault();check()}
 if(e.key==='Tab'&&!e.shiftKey){e.preventDefault();const el=e.target;el.setRangeText('    ',el.selectionStart,el.selectionEnd,'end');el.dispatchEvent(new Event('input',{bubbles:true}))}
});
document.addEventListener('click',e=>{
 const b=e.target.closest('button');if(!b)return;
 const {copy:k,filter:f,answer:a}=b.dataset,n=current?.id;
 if(b.dataset.login)return login(b.dataset.login);
 if(b.dataset.local!==undefined)return switchProfile(b.dataset.local);
 if(b.id==='logout')return logout();
 if(b.id==='identity')return accountDialog();
 if(b.id==='manage')return progressDialog();
 if(b.dataset.guess!==undefined||b.id==='again'){
 if(b.id==='again')delete attempts[n];
 else {attempts[n]=+b.dataset.guess; if(attempts[n]===((n*7+Math.floor(n/3)+1)%3))review.delete(n);else review.add(n)}
 persist('attempts',attempts);persist('review',[...review]);$('#drill').innerHTML=challenge(current);return
 }
 if(k!==undefined)return copy(k==='words'?wordCount:k==='editor'?$('#code').value:k==='example'?current.example:k==='solution'?current.solution:snippets[k][1]);
 if(f){filter=f;document.querySelectorAll('[data-filter]').forEach(x=>x.setAttribute('aria-pressed',x===b));results();return}
 if(a!==undefined){answers[n]=+a;persist('answers',answers);if(+a===current.quiz.correct)reward('quizzed',n,10);$('.quiz').innerHTML=quiz(current);return}
 switch(b.id){
 case 'theme':dark=!dark;save('theme',dark?'dark':'light');tools();break;
 case 'xp': progressDialog();break;
 case 'backup': backup();break;
 case 'restore': $('#import').click(); break;
 case 'close': $('#modal').close();break;
 case 'bookmark': if(marked.has(n))marked.delete(n);else marked.add(n);persist('marked',[...marked]);b.setAttribute('aria-pressed',marked.has(n));toast(marked.has(n)?'Добавлено в закладки':'Закладка удалена');break;
 case 'finish':reward('completed',n,30);b.disabled=true;b.textContent='Пройдено ✓';break;
 case 'help': {
 const l=current,expected='Ожидаемый вывод — '+l.expected;
 const level=(+b.dataset.step||0)%3;
 feedback([l.points[0],l.tip,expected][level]);b.dataset.step=level+1;b.textContent='Подсказка '+(level+1)+'/3';break;}
 case 'reset':undo=$('#code').value;$('#code').value=drafts[n]=current.starter;persist('drafts',drafts);$('#feedback').innerHTML='<button id="undo" class="back">Отменить сброс</button>';break;
 case 'undo':if(undo!=null){$('#code').value=drafts[n]=undo;persist('drafts',drafts);$('#feedback').innerHTML=''}break;
 case 'check':check();break;
 }
});
window.addEventListener('hashchange',render);
boot();
