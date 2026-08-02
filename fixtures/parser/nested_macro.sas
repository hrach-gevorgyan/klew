/* A macro whose body holds several steps, with a %do loop and %if logic
   around them. The steps belong to the macro, not to open code. */

%macro build_domain(domain=, indata=, outdata=, sortby=usubjid);

   %if %length(&indata) = 0 %then %do;
      %put ERROR: indata is required.;
      %return;
   %end;

   data work.&domain._pre;
      set &indata;
      length domain $ 2;
      domain = upcase("&domain");
   run;

   proc sort data=work.&domain._pre out=work.&domain._srt;
      by &sortby;
   run;

   %do i = 1 %to 2;
      data work.&domain._pass&i;
         set work.&domain._srt;
         pass = &i;
      run;
   %end;

   data &outdata;
      set work.&domain._pass2;
   run;

%mend build_domain;

%build_domain(domain=ae, indata=raw.aelog, outdata=sdtm.ae);
%build_domain(domain=cm, indata=raw.cmlog, outdata=sdtm.cm, sortby=usubjid cmstdtc);
