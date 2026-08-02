/* PROC DATASETS names its library once and its members in statements. It
   deletes, renames and modifies datasets — all real graph events that look
   nothing like data= / out=. This is the proc most likely to be silently
   skipped. */

proc datasets library=work nolist;
   delete vs_pre vs_srt vs_pass1 vs_pass2;
   change ae_all = ae_combined;
   modify adsl;
      label trt01p = "Planned Treatment";
      index create usubjid / unique;
quit;

proc datasets library=adam nolist;
   copy in=work out=adam;
      select adsl adae;
quit;
