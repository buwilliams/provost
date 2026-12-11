// The one script of the sign-in and setup pages. It copies `next` and `code` from the address
// into the hidden fields, and shows one fixed sentence for each value of `e`. Nothing from the
// address is ever shown.
(function () {
  "use strict";
  var SENTENCES = {
    wrong: "That password is not right.",
    locked: "Too many wrong tries. Sign-in is locked for fifteen minutes.",
    setup: "No password is set yet. In Provost’s terminal press w, then 2, and open the link it shows; or run “provost setup” on the machine Provost runs on, and open the link it prints.",
    short: "The password must be ten characters or more.",
    differ: "The two passwords are not the same.",
    origin: "That did not come from this page. Type it here and send it again.",
    expired: "This link has been used, is older than fifteen minutes, or is not known. For a new one, in Provost’s terminal press w, then 2; or run “provost setup” again."
  };
  var query = new URLSearchParams(window.location.search);

  var next = document.getElementById("next");
  var wanted = query.get("next");
  if (next && wanted && wanted.charAt(0) === "/" && wanted.charAt(1) !== "/") next.value = wanted;

  var code = document.getElementById("code");
  if (code && query.get("code")) code.value = query.get("code");

  var say = document.getElementById("say");
  var e = query.get("e");
  if (say && e && Object.prototype.hasOwnProperty.call(SENTENCES, e)) {
    say.textContent = SENTENCES[e];
    say.hidden = false;
  }
})();
