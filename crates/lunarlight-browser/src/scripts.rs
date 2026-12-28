//! The functions a run calls in a page. Each is one constant that takes its
//! arguments, so nothing of a plan is ever written into one: a text that is
//! the same in every run cannot be made to say something else by a marker, a
//! selector or a value.
//!
//! Each runs in a world of its own, where a page's scripts cannot have
//! replaced what it calls, and answers with a text of its own making.

/// The function the marked texts of a page are found by, handed how many a
/// run shoots.
///
/// It reads every text node and the attributes somebody meets for the
/// markers of `lunarlight-textmark`, in the page, its open shadow roots and
/// its frames of the same origin, and counts the frames it cannot look
/// into. It answers with JSON: for each marker before a text the marker as
/// it stands, where it is, its box in whole CSS pixels of the document,
/// whether any of it is seen, and whether its end is there. Whether a marker
/// is one, and what it says, is for the reader of the answer to tell.
///
/// The box is that of all the lines and elements the text goes over, and of
/// one that is seen, the part no ancestor and no frame cuts off.
pub const FIND: &str = concat!(
    r"function(most){",
    r"var found=[],frames=0,",
    r"opener=/\u200C?\uDB40\uDC28(?:\uDB40[\uDC21-\uDC27\uDC2A-\uDC7B\uDC7D\uDC7E])*\uDB40\uDC7C|\u200C?\uDB40\uDC29((?:\uDB40[\uDC21-\uDC7B\uDC7D\uDC7E]){4})\uDB40\uDC7C/g;",
    r"function shown(element){return !element.checkVisibility||element.checkVisibility({opacityProperty:true,visibilityProperty:true,contentVisibilityAuto:true});}",
    r"function clipped(element,box){",
    r"var style,edge,view,frame,at=element,fixed=false,moved=[0,0];",
    r"while(at){style=at.ownerDocument.defaultView.getComputedStyle(at);",
    r"if(!(fixed&&style.position==='static')&&/hidden|clip|auto|scroll/.test(style.overflowX+style.overflowY)&&at!==at.ownerDocument.documentElement&&at!==at.ownerDocument.body){",
    r"edge=at.getBoundingClientRect();box=[Math.max(box[0],edge.left),Math.max(box[1],edge.top),Math.min(box[2],edge.right),Math.min(box[3],edge.bottom)];}",
    r"if(style.position==='fixed'){fixed=true;}",
    r"view=at.ownerDocument.defaultView;at=at.assignedSlot||at.parentElement||(at.getRootNode().host||null);",
    r"frame=at||view===window?null:view.frameElement;if(frame){if(!shown(frame)){return [0,0,0,0];}",
    r"box=[Math.max(box[0],0),Math.max(box[1],0),Math.min(box[2],view.innerWidth),Math.min(box[3],view.innerHeight)];",
    r"edge=inner(frame);box=[box[0]+edge[0],box[1]+edge[1],box[2]+edge[0],box[3]+edge[1]];moved=[moved[0]+edge[0],moved[1]+edge[1]];at=frame;fixed=false;}}",
    r"return [box[0]-moved[0],box[1]-moved[1],box[2]-moved[0],box[3]-moved[1]];}",
    r"function inner(frame){var edge=frame.getBoundingClientRect();return [edge.left+frame.clientLeft,edge.top+frame.clientTop];}",
    r"function put(raw,where,element,boxes,whole,shift){",
    r"var box=null,at,one,cut;",
    r"for(at=0;at<boxes.length;at++){one=boxes[at];if(one.width>0&&one.height>0){box=box?[Math.min(box[0],one.left),Math.min(box[1],one.top),Math.max(box[2],one.right),Math.max(box[3],one.bottom)]:[one.left,one.top,one.right,one.bottom];}}",
    r"var visible=false;if(box){cut=clipped(element,box);visible=shown(element)&&cut[2]>cut[0]&&cut[3]>cut[1];if(visible){box=cut;}}else{box=[0,0,0,0];}",
    r"var left=Math.floor(box[0]+shift[0]),top=Math.floor(box[1]+shift[1]);",
    r"return [raw,where,left,top,Math.ceil(box[2]+shift[0])-left,Math.ceil(box[3]+shift[1])-top,visible,whole];}",
    r"function texts(root,shift){",
    r"var doc=root.ownerDocument||root,walk=doc.createTreeWalker(root,5),node=walk.currentNode,open=[],last=null,match,mark,at,range,inside;",
    r"function close(mark,node,to,whole){range=doc.createRange();range.setStart(mark.node,mark.from);range.setEnd(node,to);",
    r"found[mark.at]=put(mark.raw,'text',mark.node.parentElement||root.host||doc.documentElement,range.getClientRects(),whole,shift);}",
    r"while(node){",
    r"if(node.nodeType===3&&!/^(script|style|title|template|noscript|textarea)$/.test((node.parentElement||{}).localName||'')){opener.lastIndex=0;last=node;",
    r"while((match=opener.exec(node.data))){",
    r"if(match[1]===undefined){if(found.length<=most){open.push({raw:match[0],check:match[0].slice(-10,-2),node:node,from:opener.lastIndex,at:found.length});found.push(null);}}",
    r"else{for(at=open.length-1;at>=0;at--){if(open[at].check===match[1]){mark=open.splice(at,1)[0];close(mark,node,match.index,true);break;}}}}}",
    r"else if(node.nodeType===1){",
    r"['placeholder','title','aria-label','alt','value'].forEach(function(name){var said=name==='value'?(/^(button|submit|reset)$/.test(node.type)&&node.localName==='input'?node.value:null):node.getAttribute(name);",
    r"if(said){opener.lastIndex=0;while((match=opener.exec(said))){if(match[1]===undefined&&found.length<=most){var from=opener.lastIndex,ends=said.indexOf('\uDB40\uDC29'+match[0].slice(-10,-2)+'\uDB40\uDC7C',from)>=0;",
    r"found.push(put(match[0],name,node,[node.getBoundingClientRect()],ends,shift));opener.lastIndex=from;}}}});",
    r"if(node.shadowRoot){texts(node.shadowRoot,shift);}",
    r"if(/^i?frame$/.test(node.localName)){inside=null;try{inside=node.contentDocument;}catch(e){}",
    r"if(inside&&inside.documentElement){at=inner(node);texts(inside,[shift[0]+at[0],shift[1]+at[1]]);}else{frames++;}}}",
    r"node=walk.nextNode();}",
    r"open.forEach(function(mark){close(mark,mark.node,mark.node.data.length,false);});}",
    r"texts(document,[window.scrollX,window.scrollY]);",
    r"return JSON.stringify({texts:found,frames:frames});}",
);

/// The function that draws a box around a rectangle of the document, handed
/// its corner and its size, in place of the one it drew before.
///
/// The box is in the browser's top layer where it has one, so that a dialog
/// does not cover it, and takes no room, so that nothing moves.
pub const HIGHLIGHT: &str = concat!(
    r"function(x,y,width,height){",
    r"var id='lunarlight-highlight',box=document.getElementById(id);if(box){box.remove();}",
    r"box=document.createElement('div');box.id=id;box.setAttribute('popover','manual');",
    r"box.style.cssText='all:initial;position:absolute;display:block;box-sizing:border-box;pointer-events:none;",
    r"margin:0;padding:0;background:transparent;border:2px solid #e6007a;border-radius:3px;z-index:2147483647;",
    r"left:'+(x-4)+'px;top:'+(y-4)+'px;width:'+(width+8)+'px;height:'+(height+8)+'px';",
    r"document.documentElement.appendChild(box);if(box.showPopover){box.showPopover();}return 'done';}",
);

/// The function a step is carried out by, handed what to do, the selector of
/// the element, the value, and the origin a value is for.
///
/// `fill` sets a field as somebody who types does, with the events a page
/// listens for, on a page of that origin alone, which it asks in the same
/// call, so that a page that led elsewhere is told nothing; `click` clicks once the call is answered, since a click may
/// leave the page; `wait` asks for an element that is there and shown, and
/// `address` for the page's address without its query. It answers `done`;
/// `absent`, where there is nothing to do it to yet; `elsewhere`, where the
/// page is of another origin; or `unfit`, where there never will be anything
/// to do it to: the selector is none, or the element takes no text.
pub const ACT: &str = concat!(
    r"function(action,selector,value,origin){",
    r"if(action==='fill'&&location.origin!==origin){return 'elsewhere';}",
    r"if(action==='address'){return location.origin+location.pathname===value?'done':'absent';}",
    r"function find(root){var hit=root.querySelector(selector),all,at;if(hit){return hit;}all=root.querySelectorAll('*');for(at=0;at<all.length;at++){if(all[at].shadowRoot&&(hit=find(all[at].shadowRoot))){return hit;}}return null;}",
    r"var element;try{element=find(document);}catch(e){return 'unfit';}",
    r"if(!element||(element.checkVisibility&&!element.checkVisibility({visibilityProperty:true}))){return 'absent';}",
    r"if(action==='wait'){return 'done';}",
    r"if(element.disabled){return 'absent';}",
    r"if(action==='click'){setTimeout(function(){element.click();},0);return 'done';}",
    r"var kind=element.localName==='textarea'?HTMLTextAreaElement:element.localName==='input'?HTMLInputElement:null;",
    r"if(!kind||element.readOnly||/^(checkbox|radio|file|button|submit|reset|image|hidden)$/.test(element.type)){return 'unfit';}",
    r"element.focus();Object.getOwnPropertyDescriptor(kind.prototype,'value').set.call(element,value);",
    r"element.dispatchEvent(new Event('input',{bubbles:true,composed:true}));element.dispatchEvent(new Event('change',{bubbles:true}));return 'done';}",
);

/// The function that answers with every element that may have a shadow root
/// and shows none, which only the browser can tell a closed one of.
pub const HOSTS: &str = concat!(
    r"function(){return Array.from(document.querySelectorAll('*')).filter(function(element){",
    r"return !element.shadowRoot&&(element.localName.indexOf('-')>0||",
    r"/^(article|aside|blockquote|body|div|footer|h[1-6]|header|main|nav|p|section|span)$/.test(element.localName));}).slice(0,10000);}",
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_function_is_one_constant_that_takes_its_arguments() {
        for (script, begins) in [
            (FIND, "function(most){"),
            (HIGHLIGHT, "function(x,y,width,height){"),
            (ACT, "function(action,selector,value,origin){"),
            (HOSTS, "function(){"),
        ] {
            assert!(script.starts_with(begins), "{begins}");
            assert!(script.ends_with('}'), "{begins}");
            assert!(!script.contains('"') && !script.contains('\n'), "{begins}");
        }
    }
}
