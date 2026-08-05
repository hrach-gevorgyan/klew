/*----------------------------------------------------------------------------
  Macro    : %trt_emergent
  Purpose  : Flag treatment-emergent records against the treatment period.
  Params   : startdt= analysis start date on the record
             trtsdt=  first dose date, from ADSL
             trtedt=  last dose date, from ADSL
             flag=    the flag to create, Y or blank
             window=  days after last dose still counted as emergent
  Example  : %trt_emergent(startdt=ASTDT, trtsdt=TRTSDT, trtedt=TRTEDT, flag=TRTEMFL, window=30);
  ----------------------------------------------------------------------------
  The follow-up window is a protocol decision, not a programming one: SAP
  section 6.1 counts an event as emergent up to 30 days after last dose. It is
  a parameter so the number appears once in this study rather than thirty
  times, each of which could be edited alone.
  ----------------------------------------------------------------------------*/
%macro trt_emergent(startdt=, trtsdt=, trtedt=, flag=TRTEMFL, window=30);

   length &flag $1;
   &flag = "";

   if not missing(&startdt) and not missing(&trtsdt) then do;
      if &startdt >= &trtsdt then do;
         if missing(&trtedt) then &flag = "Y";
         else if &startdt <= &trtedt + &window then &flag = "Y";
      end;
   end;

%mend trt_emergent;
