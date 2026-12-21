(()=>{
  const r=document.getElementById('provost-study')
  const $=s=>r.querySelector(s)
  const glyph={
    power:'M12 3v9 M6.3 5.8a9 9 0 1 0 11.4 0',
    search:'M17 10a7 7 0 1 1-14 0 7 7 0 0 1 14 0 M15 15l6 6',
    left:'M3 5h18v14H3z M9 5v14',right:'M3 5h18v14H3z M15 5v14',next:'M9 6l6 6-6 6',prev:'M15 6l-6 6 6 6',
    grow:'M4 10V4h6 M20 14v6h-6 M4 4l6 6 M20 20l-6-6',shrink:'M10 4v6H4 M14 20v-6h6 M4 4l6 6 M20 20l-6-6',
    up:'M6 15l6-6 6 6',x:'M6 6l12 12M6 18L18 6',check:'M4 12l5 5L20 6',
    info:'M12 3a9 9 0 1 0 .01 0 M12 7v6m0 3v.4',target:'M12 3a9 9 0 1 0 .01 0 M12 7a5 5 0 1 0 .01 0 M12 12h.01',
    features:'M3 4h7v7H3z M14 4h7v7h-7z M3 15h7v6H3z M14 15h7v6h-7z',
    tasks:'M3 7l2 2 4-5m3 3h9 M3 17l2 2 4-5m3 3h9',activity:'M2 12h5l3-8 4 16 3-8h5',
    sources:'M3 6a2 2 0 0 1 2-2h5l2 3h7a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z M3 10h18',
    runs:'M4 5h16v14H4z M8 9l3 3-3 3m5 0h3',report:'M6 3h8l4 4v14H6z M14 3v5h4 M9 12h6m-6 4h4',
    link:'M10 7l2-2a5 5 0 0 1 7 7l-2 2 M14 17l-2 2a5 5 0 0 1-7-7l2-2 M9 15l6-6',
    unlink:'M10 7l2-2a5 5 0 0 1 7 7l-2 2 M14 17l-2 2a5 5 0 0 1-7-7l2-2 M4 3l2 2m12 14l2 2',
    jump:'M5 19L19 5M7 5h12v12',lamp:'M12 2v20M2 12h20M5 5l14 14M5 19L19 5',
    upload:'M12 16V3M7 8l5-5 5 5 M4 15v5h16v-5',clock:'M12 3a9 9 0 1 0 .01 0 M12 7v5l3 2',
    dots:'M4 12h.1m7.8 0h.1m7.8 0h.1',home:'M3 10l9-7 9 7v10h-7v-6h-4v6H3z',
    add:'M5 12h14M12 5v14',sliders:'M3 6h6m4 0h8 M3 12h11m4 0h3 M3 18h3m4 0h11 M9 4v4h4V4z M14 10v4h4v-4z M6 16v4h4v-4z',
    layers:'M3 8l9-5 9 5-9 5zM3 12l9 5 9-5M3 16l9 5 9-5'
  }
  const icon=k=>'<svg viewBox="0 0 24 24" aria-hidden="true"><path d="'+glyph[k]+'"/></svg>'
  const safe=v=>String(v).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;')
  const button=(action,value,html,cls='',label='',extra='')=>'<button type="button" data-action="'+action+'" data-value="'+value+'" class="'+cls+'" '+(label?'aria-label="'+safe(label)+'" title="'+safe(label)+'" ':'')+extra+'>'+html+'</button>'
  const products={
    lantern:{name:'Lantern',velocity:'−0.12',pace:'8m',title:'Share a book',feature:'find',question:'Can I share a book with a friend in under a minute yet?',
      answer:'The last test took 75 seconds. Both features passed, but the full trip is still 15 seconds over the limit.',
      metrics:[['Find a friend','30 s'],['Choose a book','25 s'],['Confirm sharing','20 s']],
      follow:'Where would you start?',end:'Finding a friend. The test reader typed a full name twice. I’m checking whether recent contacts can save that time.',
      outcome:'Share a book in under a minute',source:'Reader interviews',quote:'“When I finish a book, I want to pass it straight to a friend.”',
      decision:'May Lantern remember recent recipients?',why:'The agent can try a faster picker using recent recipients. Saving people’s names would change what Lantern keeps on the device.',
      event:'Sharing took 75 seconds',run:'Share a book with a friend',stamp:'RUN-42',second:'send'},
    grove:{name:'Grove',velocity:'0.04',pace:'12m',title:'Weekly harvest',feature:'basket',question:'Can two growers edit the same harvest list?',
      answer:'Yes. I tested two people adding produce at the same time. Neither entry was lost.',
      metrics:[['Baskets checked','12'],['Missing entries','0']],
      follow:'What happens offline?',end:'I’m running the same test with one phone offline. Its edits should appear when it reconnects.',
      outcome:'Keep one accurate harvest list',source:'Market day notes',quote:'“We’re packing in two sheds. We need to see the same list.”',
      event:'Shared list passed the online test',run:'Edit a basket together',stamp:'RUN-18'},
    folio:{name:'Folio',velocity:'−0.08',pace:'6m',title:'Print layouts',feature:'print',question:'Is the printed catalog ready to review?',
      answer:'Yes. All 16 pages fit on both paper sizes, including the two long biographies.',
      metrics:[['A4','16 pages'],['US Letter','16 pages']],
      follow:'Did the image captions stay together?',end:'Every caption is on the same page as its image. The print proof is ready for a look.',
      outcome:'Publish a readable catalog',source:'Exhibition brief',quote:'“A reader should always be able to see the work and its caption together.”',
      event:'Print proofs passed review',run:'Check both paper sizes',stamp:'RUN-09'}
  }
  const features={
    find:{name:'Find a friend',state:'In progress',description:'Help readers choose the right person without typing a full name.',task:'Test recent contacts',goal:'Pick the intended reader',result:'Correct friend selected',note:'The reader searched twice before selecting Sam. The feature worked, but finding Sam took half the target time for the whole trip.',facts:[['Time to select','30 seconds'],['Searches','2'],['Wrong recipients','0']]},
    send:{name:'Send a book',state:'Complete',description:'Confirm the book and its recipient before sharing.',task:'Check delivery',goal:'Deliver one copy',result:'One copy delivered',note:'Sam received the chosen title. The sender saw the delivery confirmation once.',facts:[['Confirmation','20 seconds'],['Copies sent','1']]},
    basket:{name:'Shared baskets',state:'In progress',description:'Keep a harvest list up to date as growers pack baskets together.',task:'Check offline edits',goal:'Save every edit',result:'Online test passed',note:'Two growers edited the same basket. The second phone showed both entries. The offline test is still running.',facts:[['Baskets checked','12'],['Edits lost','0']]},
    print:{name:'Export a catalog',state:'Complete',description:'Keep images, captions and biographies readable in print.',task:'Inspect print proofs',goal:'Keep captions with images',result:'All captions stayed with their images',note:'Both versions preserved the artwork order and kept every caption beside its image.',facts:[['Paper sizes','2'],['Clipped captions','0']]}
  }
  const sessions={
    lantern:{product:'lantern',ready:true},find:{product:'lantern',ready:false,title:'Find a friend',
      question:'Why did the search take 30 seconds?',answer:'The reader searched for Sam, found three people, then tried again with a surname.',
      metrics:[['First search','12 s'],['Second search','13 s'],['Select Sam','5 s']],
      follow:'Can we make that faster?',end:'I’m comparing the current picker with a list of recent contacts using sample names. I’ll keep the live contact data unchanged.'},
    grove:{product:'grove',ready:false},folio:{product:'folio',ready:true}
  }
  const themes={walnut:['Walnut','#291d16','#f2ce8e'],paper:['Paper','#fffdf9','#265982'],pine:['Pine','#142725','#8edbab'],dusk:['Dusk','#211e36','#c3aaff']}
  const sessionInfo=id=>({...products[sessions[id].product],...sessions[id]})
  const rootPath=id=>sessions[id].path?.slice() || (id==='find'?['home','features','fea-find']:['home'])
  let product='lantern',session='lantern',path=['home'],linked=true,theme='walnut',left=true,right=true,wide=false,mobile='center'
  const staged={}
  const here=()=>path.at(-1)
  const productSessions=(key=product)=>Object.keys(sessions).filter(id=>sessions[id].product===key)
  const selected=key=>'aria-current="'+key+'"'
  function homeOf(id){product=sessions[id].product;path=rootPath(id)}
  function swatch(key){
    const [,a,b]=themes[key]
    return '<span class="pv-swatch" style="background:linear-gradient(125deg,'+a+' 55%,'+b+' 55%)"></span>'
  }
  function west(){
    $('#pv-selection').innerHTML='<div class="pv-product pv-labels"><span class="pv-kicker">Products</span><span>Velocity</span><span>Pace</span></div>'+
      Object.entries(products).map(([id,p])=>button('product',id,'<span>'+p.name+'</span><span>'+p.velocity+'</span><span>'+p.pace+'</span>','pv-product','',selected(product===id))).join('')+
      button('sessions','','<span class="pv-kicker">Open sessions</span>','pv-section','Browse sessions for '+products[product].name)+
      productSessions().map(id=>{
        const item=sessionInfo(id)
        return button('session',id,'<span class="pv-status '+(item.ready?'':'working')+'"></span><span>'+item.title+'<small>'+(item.ready?'Ready':'Working')+'</small></span>','pv-session','',selected(session===id))
      }).join('')
    $('#pv-palette').innerHTML=swatch(theme)+'<span style="flex:1">'+themes[theme][0]+'</span>'+icon('up')
    $('#pv-palette').setAttribute('aria-label','Theme, '+themes[theme][0])
    $('#pv-themes').innerHTML=Object.entries(themes).map(([key,[name]])=>button('theme',key,swatch(key)+name,'','',selected(theme===key))).join('')
  }
  function center(){
    const item=sessionInfo(session)
    const tabs=productSessions().map(id=>button('session',id,sessionInfo(id).title,'pv-tab','',
      'role="tab" aria-selected="'+(session===id)+'" tabindex="'+(id===(item.product===product?session:product)?0:-1)+'" aria-controls="pv-transcript"')).join('')
    $('#pv-center-head').innerHTML=button('left','',icon('left'),'pv-panel',left&&!wide?'Hide Products':'Show Products')+
      '<div class="pv-tabs" role="tablist" aria-label="'+products[product].name+' sessions">'+tabs+'</div>'+
      button('new-session','',icon('add'),'pv-new','New session for '+(installPage(here())?products[product].name:record()))+
      (!linked?button('jump','',item.name+icon('jump'),'pv-jump','Open this session’s record'):'')+
      button('right','',icon('right'),'pv-panel',right?'Hide details':'Show details')
    const tab=$('.pv-tab[aria-selected=true]')
    if(tab) $('.pv-tabs').scrollLeft=Math.max(0,tab.offsetLeft+tab.offsetWidth-$('.pv-tabs').clientWidth)
    $('#pv-transcript').setAttribute('aria-label',item.title)
    if($('#pv-transcript').dataset.id===session){
      $('.pv-pinned')?.remove()
      if(item.product!==product)$('#pv-transcript').insertAdjacentHTML('afterbegin','<div class="pv-pinned">'+item.title+' · '+item.name+'</div>')
      return
    }
    const turn=(ask,body)=>'<div class="pv-turn'+(ask?' pv-question':'')+'"><span aria-hidden="true">'+(ask?'❯':'•')+'</span><div>'+body+'</div></div>'
    const metrics=item.metrics.length?'<div class="pv-data">'+item.metrics.map(([k,v])=>'<div>'+safe(k)+' <span>'+safe(v)+'</span></div>').join('')+'</div>':''
    $('#pv-transcript').innerHTML=(item.product!==product ? '<div class="pv-pinned">'+item.title+' · '+item.name+'</div>' : '')+
      (item.context?turn(false,'New session · '+safe(item.context)):
        turn(true,safe(item.question))+turn(false,safe(item.answer)+metrics)+turn(true,safe(item.follow))+turn(false,safe(item.end)))
    $('#pv-transcript').dataset.id=session
  }
  const nav=(id,label,ico,num='',sub='')=>button('go',id,(ico?icon(ico):'')+'<span>'+label+(sub?'<small>'+sub+'</small>':'')+'</span>'+(num?'<em>'+num+'</em>':'')+icon('next'),'pv-nav'+(id==='needs'?' pv-needs':''),'',ico?'data-icon="'+ico+'"':'')
  const group=html=>'<div class="pv-ew">'+html+'</div>'
  const label=text=>'<h3 class="pv-kicker">'+text+'</h3>'
  const heading=text=>'<h2>'+text+'</h2>'
  const note=text=>'<p class="pv-note">'+text+'</p>'
  const fact=text=>'<p class="pv-fact">'+text+'</p>'
  const pair=([key,value])=>'<div class="pv-pair"><span>'+key+'</span><strong>'+value+'</strong></div>'

  // All samples live in memory. The agent owns the prompt and input.
  const notebook = new Map()
  const at = key => {
    if (!notebook.has(key)) notebook.set(key, Object.create(null))
    return notebook.get(key)
  }
  const installPage = page => !!pvInstallationTitle(page) || page==='all-needs'
  const intake = () => ['uploads','new-product','install-intake'].includes(here())
  const mayDrop = () => !installPage(here()) || intake()
  function scope(key=product,trail=path) {
    const p=products[key]
    for(const page of [...trail].reverse()){
      if(installPage(page)) return ['inbox','Awaiting a Product']
      if(page.startsWith('fea-')) return [page,features[page.slice(4)].name]
      if(page.startsWith('task-')) return [page,features[page.slice(5)].task]
      if(page==='outcome') return [page,p.outcome]
      if(page==='release') return [page,pvReleaseName(key)]
      if(['home','manage','features','tasks','outcomes','releases','needs','activity','runs','settings','measures','delivery','variations'].includes(page)) break
    }
    return ['home',p.name]
  }
  const record=()=>scope()[1]
  const bucket=(key=product,area=scope()[0])=>area==='inbox'?'inbox':key+'/'+area
  const sourcesState=()=>at('sources/'+bucket())
  const owner=()=>at(product).preferred?.[scope()[0]] || (product==='lantern' && ['fea-find','task-find'].includes(scope()[0])?'find':product)
  const allFiles=()=>staged[bucket()]||[]
  const parentTitle=(page,key=product)=>pvInstallationTitle(page)||pvOperationsTitle(page)||pvSourcesTitle(page)||pvHistoryTitle(page)||pvRecordTitle(page,products[key],features)
  const actions=new Map()
  const positions=new Map()
  let railPosition
  let review,notice
  const clearReview=()=>{review=undefined;notice=''}
  function helpers(state,registry){
    const field=(id,title,placeholder='')=>'<label class="pv-field">'+safe(title)+
      '<textarea rows="2" data-field="'+id+'" placeholder="'+safe(placeholder)+'">'+safe(state[id]||'')+'</textarea></label>'
    function register(id,title,message,submit,done,required=[]){
      if(state[id] && message) return '<p class="pv-done">'+icon('check')+done+'</p>'
      registry.set(id,{id,title,message,submit,done,required,state})
      return button('review',id,message?title:submit,message?'pv-nav pv-action':'pv-submit')
    }
    return {act:register,field,form:(id,title,submit,done,required)=>register(id,title,'',submit,done,required)}
  }
  function pageState(key=product,page=here(),area=scope()[0]){
    if(installPage(page)) return at('workspace')
    if(pvSourcesTitle(page)) return at('sources/'+bucket(key,area))
    return at(key)
  }
  // The rail and command menu use the same links, forms and available actions.
  function renderPage(key,trail,registry){
    const page=trail.at(-1),[area,name]=scope(key,trail)
    const local=bucket(key,area)
    const ui={page,p:products[key],product:key,features,session,productSessions:()=>productSessions(key),
      sessionInfo,record:name,scope:area,files:staged[local]||[],nav,group,label,heading,note,fact,pair,
      state:pageState(key,page,area),button,safe,icon,products,lantern:at('lantern'),
      title:id=>parentTitle(id,key),sourceCount:notebook.get('sources/'+local)?.savedSources?.length||0}
    Object.assign(ui,helpers(ui.state,registry))
    return pvRecords(ui)||pvSources(ui)||pvOperations(ui)||pvHistory(ui)||pvInstallation(ui)
  }
  function east(){
    const p=products[product],page=here(),back=path.at(-2)
    actions.clear()
    const backName=back && parentTitle(back)
    const returnLabel=review?parentTitle(page):backName
    $('#pv-details-head').innerHTML=(returnLabel?
      button('back','',icon('prev')+'<span>'+safe(returnLabel)+'</span>','pv-back','Back to '+returnLabel):heading(p.name))+
      '<div class="pv-icons">'+button('home','',icon('home'),'',p.name+' home')+
      button('expand','',icon(wide?'shrink':'grow'),'pv-panel',wide?'Restore workspace':'Expand details to full screen')+'</div>'
    const content=renderPage(product,path,actions)
    const body=review?
      label('Preview · '+(installPage(page)?'Provost':p.name))+heading(review.title)+note(review.message)+
      fact('This is a rehearsal. No live work will change.')+group(button('confirm',review.id,review.submit,'pv-submit')+
        button('back','','Cancel','pv-nav')):content
    const rail=$('#pv-context')
    rail.innerHTML=(notice&&!body.includes(notice)?'<p class="pv-done" role="status">'+icon('check')+notice+'</p>':'')+
      (body||heading('Page unavailable')+note('Go back to continue.'))
    $('.pv-drag').innerHTML=icon('upload')+'<span>Drop files on</span><strong>'+safe(record())+'</strong>'+
      (record()!==p.name && !intake()?'<span>'+p.name+'</span>':'')
    attachments()
  }
  function attachments(){
    const files=allFiles()
    const destination=intake()?'install-intake':'source-files'
    const stagedText=files.length && mayDrop()?'<div class="pv-files">'+
      (here()===destination?label('Staged for '+safe(record())):
        button('go',destination,'<span>Staged for '+safe(record())+'</span>'+icon('next'),'pv-nav pv-staged'))+
      files.map((name,i)=>'<div class="pv-file"><span>'+safe(name)+'</span>'+button('remove',i,icon('x'),'','Remove '+name)+'</div>').join('')+'</div>':''
    $('#pv-drop').innerHTML=review?'':stagedText+'<footer>'+
      (mayDrop()?button('files','',icon('upload')+'Add files','','Add files to '+record()):'<span class="pv-demo">Study</span>')+
      button('link','',icon(linked?'link':'unlink')+(linked?'Linked':'Unlinked'),'pv-link',
        linked?'Unlink session and details':'Link to the current record','aria-pressed="'+linked+'"')+'</footer>'
  }
  function complete(action){
    const {state,id,done}=action
    if(id==='source-file-save'){
      state.savedSources=[...new Set([...(state.savedSources||[]),...allFiles()])]
      delete staged[bucket()]
    }
    if(id==='decisionSaved'){state.deferred=false;state.reopenDecision=false}
    if(id==='ops-saved-cap')state.draftBudget=state['ops-cap'].trim().replace(/^\$/,'')
    if(id==='reopenDecision'){state.deferred=false;state.decisionSaved=false}
    if(id==='deferred')state.reopenDecision=false
    if(id==='requestSaved'){
      state.requests??=[]
      state.requests.push({about:record(),text:state.request})
      state.request=''
    }
    if(id==='taskAdded'||id==='featureAdded'||id==='outcomeAdded'||id==='releaseAdded'){
      const type=id.slice(0,-5)
      state.created??=[]
      state.created.push({type,name:state[type+'Name'],about:record()})
      state[type+'Name']=''
    }
    if(id.startsWith('paused-')) state['started-'+id.slice(7)]=false
    if(id.startsWith('started-')) state['paused-'+id.slice(8)]=false
    state[id]=true
    clearReview()
    notice=done
  }
  function checkAction(action){
    for(const id of action.required){
      const field=$('[data-field="'+id+'"]')
      if(!String(action.state[id]||'').trim()){
        field?.setCustomValidity('Fill in this field to continue.')
        field?.reportValidity()
        field?.focus()
        return false
      }
    }
    return true
  }
  function draw(reset=true){
    Object.assign(r.dataset,{theme,session,page:here(),linked,left:left?'on':'off',right:right||wide?'on':'off',wide,mobile})
    $('#pv-switch').innerHTML=[['west','Workspace'],['center','Session'],['east','Details']].map(([id,name])=>button('mobile',id,name,'','',selected(mobile===id))).join('')+
      button('commands','',icon('search'),'pv-search','Search sessions, pages and actions','aria-haspopup="dialog"')
    west();center();east()
    if(reset)$('#pv-context').scrollTop=0
  }
  function palette(open){
    $('#pv-themes').hidden=!open
    $('#pv-palette').setAttribute('aria-expanded',String(open))
  }
  function followPage(){
    if(linked&&!installPage(here()))session=owner()
  }
  function go(page){
    clearReview()
    if(page===here()) return
    path.push(page)
    right=true;mobile='east'
    followPage()
  }
  function choose(id){
    if(!sessions[id])return
    clearReview()
    session=id;mobile='center';wide=false
    if(linked){
      homeOf(id)
      const pref=at(product).preferred??={}
      pref[scope()[0]]=session
    }
  }
  function newSession(){
    const id='new'+Object.keys(sessions).length
    const n=productSessions().filter(k=>sessions[k].context).length+1
    const local=installPage(here())?['home']:path.slice()
    sessions[id]={title:'New session'+(n===1?'':' '+n),ready:true,product,path:local,
      context:installPage(here())?products[product].name:record()}
    choose(id)
  }
  // Browser Back and Forward restore both panes.
  const snapshot=()=>({product,session,path:[...path],linked,mobile})
  const address=()=> '#/'+product+'/'+path.slice(1).join('/')
  function save(move=false){
    const fn=move?'pushState':'replaceState'
    history[fn](snapshot(),'',address())
  }
  function readAddress(s){
    const route=location.hash.slice(2).split('/').filter(Boolean)
    if(!Object.hasOwn(products,route[0]))return
    product=route.shift()
    const sample=products[product]
    path=['home']
    for(const id of route){
      if(!/^[a-z0-9-]+$/.test(id)||!parentTitle(id)) break
      if(/^(fea|task|attempts|evidence|progress)-/.test(id)&&![sample.feature,sample.second].includes(id.split('-')[1]))break
      path.push(id)
    }
    linked=s?.linked!==false
    session=s&&Object.hasOwn(sessions,s.session)?s.session:owner()
    mobile=s?.mobile||(path.length>1?'east':'center')
    right=true;clearReview()
  }
  $('#pv-context').addEventListener('input',event=>{
    if(!event.target.dataset.field)return
    event.target.setCustomValidity('')
    pageState()[event.target.dataset.field]=event.target.value
  })
  function back(){
    if(review){clearReview();return}
    if(path.length>1)path.pop()
    clearReview();followPage()
  }
  function commandList(){
    palette(false)
    const entries=Object.keys(sessions).map(value=>{
      const item=sessionInfo(value)
      return {action:'session',value,title:item.title,ready:item.ready,shortcut:'Open sessions',
        detail:[item.name,item.context!==item.name&&item.context,item.ready?'Ready':'Working'].filter(Boolean).join(' · '),
        keywords:'open sessions agents conversations running',local:product===item.product}
    })
    const add=(action,value,title,detail,icon,keywords='',shortcut=false)=>{
      entries.push({action,value,title,detail,icon,keywords,local:true,preferred:true,shortcut:shortcut?'Quick actions':''})
    }
    const name=products[product].name
    add('home','','Home',name,'home','product overview')
    add('new-session','','New session',installPage(here())?name:record(),'add','start agent conversation',true)
    if(!linked)add('jump','','Go to session record',sessionInfo(session).title,'jump','jump',true)
    add('link','',linked?'Unlink session':'Link session',record(),linked?'unlink':'link','follow details',true)
    if(mayDrop()&&!review){
      add('files','','Add files',record(),'upload','choose upload attach',true)
      allFiles().forEach((file,i)=>add('remove',String(i),'Remove '+file,record(),'x','remove staged file'))
    }
    if(path.length>1||review)add('back','',review?'Cancel review':'Back',review?.title||parentTitle(path.at(-2)),'prev')
    if($('#pv-switch').offsetWidth){
      for(const [key,title] of [['west','Workspace'],['center','Session'],['east','Details']]){
        add('mobile',key,'Show '+title,'View','layers')
      }
    }else{
      add('left','',left&&!wide?'Hide Products':'Show Products','View','left','left rail')
      add('right','',right||wide?'Hide details':'Show details','View','right','right rail')
      add('expand','',wide?'Restore workspace':'Expand details to full screen','View',wide?'shrink':'grow',
        wide?'exit fullscreen restore right rail width':'right rail fullscreen maximize')
    }
    for(const [id,[title]] of Object.entries(themes))add('theme',id,title,'Theme','sliders','appearance colors')
    if(!review){
      for(const [id,item] of actions){
        if(!item.message)add('review',id,item.submit,item.title,'check','save form')
      }
    }
    return entries.concat(pvRailCommands({product,products,scope,installPage,parentTitle,renderPage}))
  }
  function runCommand({action,value,route}){
    if(route&&action!=='product'){
      dispatch('route',route.key,{trail:route.trail})
      if(!action){
        const field=$('#pv-context textarea')
        ;(field||$('.pv-back'))?.focus()
        return
      }
    }
    dispatch(action,value)
    if(['session','new-session','restore-example'].includes(action))$('#pv-transcript').focus({preventScroll:true})
  }
  const commands=pvCommandMenu(r,commandList,runCommand,icon,safe)
  $('.pv-west-head .pv-search').innerHTML=icon('search')+'<kbd>'+(/Mac/.test(navigator.platform)?'⌘ K':'Ctrl K')+'</kbd>'
  function handle(event){
    const btn=event.target.closest('button')
    if(!btn||!r.contains(btn))return
    dispatch(btn.dataset.action,btn.dataset.value,{keyboard:event.detail===0,tab:btn.classList.contains('pv-tab')})
  }
  function dispatch(action,value='',{keyboard=false,tab=false,trail}={}){
    if(action==='commands'){commands.open();return}
    if(action==='palette'){palette($('#pv-themes').hidden);return}
    palette(false)
    const prior=here(),oldAddress=address(),oldSession=session
    const previousScroll=$('#pv-context').scrollTop
    if(!review)positions.set(address(),previousScroll)
    const cancellingId=action==='back' && review?.id
    let focus=''
    notice=''
    switch(action){
      case 'route':
        clearReview()
        product=value;path=trail.slice();right=true;mobile='east'
        followPage()
        break
      case 'theme':theme=value;focus='#pv-palette';break
      case 'mobile':mobile=value;wide=false;break
      case 'left':left=wide||!left;wide=false;break
      case 'right':right=!(right||wide);wide=false;break
      case 'expand':
        if(!wide)railPosition={address:oldAddress,scroll:previousScroll}
        wide=!wide
        if(wide)mobile='east'
        break
      case 'workspace':go('workspace');break
      case 'sessions':go('sessions');break
      case 'home':
        clearReview();path=['home'];right=true;mobile='east';followPage()
        break
      case 'product':
        clearReview()
        product=value||product;path=['home'];right=true;wide=false
        if(linked){session=owner();mobile='center'}else mobile='east'
        break
      case 'session':choose(value);break
      case 'new-session':newSession();focus='#pv-transcript';break
      case 'jump':clearReview();homeOf(session);right=true;mobile='east';break
      case 'link':linked=!linked;if(linked)followPage();break
      case 'go':go(value);focus='.pv-back';break
      case 'back':
        back()
        focus='[data-action="go"][data-value="'+prior+'"]'
        break
      case 'review': {
        const item=actions.get(value)
        if(!item||!checkAction(item))return
        if(item.message)review=item
        else complete(item)
        break
      }
      case 'confirm':if(review?.id===value)complete(review);break
      case 'files':$('#pv-file').click();return
      case 'remove':staged[bucket()].splice(Number(value),1);east();return
      case 'all-needs':product='lantern';path=['home','needs','decision'];followPage();break
      case 'filter':at(product).activeOnly=value==='active';back();break
      case 'restore-example':{
        const id='saved-'+product
        const p=products[product]
        sessions[id]={product,ready:true,title:p.source,path:['home','sources','source-original'],
          question:'Which source led to this work?',answer:p.quote,metrics:[],
          follow:'What should the product do?',end:p.outcome}
        choose(id)
        break
      }
      default:return
    }
    const moved=oldAddress!==address()||oldSession!==session
    draw(moved||['home','back','review','confirm'].includes(action))
    if(action==='back')$('#pv-context').scrollTop=positions.get(address())||0
    if(action==='expand'){
      $('#pv-context').scrollTop=!wide&&railPosition?.address===oldAddress?railPosition.scroll:previousScroll
      $('[data-action="expand"]').focus({preventScroll:true})
    }else if(!moved&&['theme','mobile','link','left','right'].includes(action))$('#pv-context').scrollTop=previousScroll
    save(moved)
    if(review){
      $('.pv-back')?.focus({preventScroll:true})
    }else if(cancellingId){
      $('[data-action="review"][data-value="'+cancellingId+'"]')?.focus()
    }else if(keyboard){
      const wanted=tab?'.pv-tab[aria-selected=true]':focus||'[data-action="'+action+'"][data-value="'+value+'"]'
      ;($(wanted)||$('.pv-back'))?.focus({preventScroll:true})
    }
  }
  r.addEventListener('click',handle)
  document.addEventListener('keydown',event=>{
    if(event.target.closest('.pv-tab')&&['ArrowLeft','ArrowRight','Home','End'].includes(event.key)){
      const tabs=[...r.querySelectorAll('.pv-tab')]
      const i=tabs.indexOf(event.target)
      const step=event.key==='ArrowLeft'?-1:1
      const to=event.key==='Home'?0:event.key==='End'?tabs.length-1:(i+step+tabs.length)%tabs.length
      event.preventDefault();tabs[to].click();return
    }
    if(event.key!=='Escape')return
    if(!$('#pv-themes').hidden){palette(false);$('#pv-palette').focus()}
    else if(review){$('.pv-back')?.click()}
    else if(wide)dispatch('expand')
    else if(event.target.closest('.pv-east')&&path.length>1)$('.pv-back').click()
  })
  document.addEventListener('pointerdown',e=>{if(!e.target.closest('.pv-theme-area'))palette(false)})
  const rail=$('.pv-east')
  function stage(files){
    const names=Array.from(files,f=>f.name)
    if(!names.length||!mayDrop()||review)return
    staged[bucket()]=[...new Set([...allFiles(),...names])]
    sourcesState()['source-file-save']=false
    east()
  }
  $('#pv-file').addEventListener('change',event=>{stage(event.target.files);event.target.value=''})
  for(const name of ['dragenter','dragover','drop']){
    document.addEventListener(name,event=>{
      if(!event.dataTransfer?.types.includes('Files'))return
      event.preventDefault()
      const inside=rail.contains(event.target)&&mayDrop()&&!review
      $('.pv-drag').hidden=!inside||name==='drop'
      if(name==='drop'){if(inside)stage(event.dataTransfer.files)}
      else event.dataTransfer.dropEffect=inside?'copy':'none'
    })
  }
  rail.addEventListener('dragleave',event=>{if(!rail.contains(event.relatedTarget))$('.pv-drag').hidden=true})
  document.addEventListener('dragend',()=>{$('.pv-drag').hidden=true})
  window.addEventListener('popstate',e=>{
    commands.close()
    positions.set(address(),$('#pv-context').scrollTop)
    readAddress(e.state)
    draw()
    $('#pv-context').scrollTop=positions.get(address())||0
  })
  readAddress(history.state)
  draw()
  save()
})()
